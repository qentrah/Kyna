// Measure persistent clients with a dedicated socket per user and no retries.
package main

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"log"
	"net"
	"net/http"
	"os"
	"os/exec"
	"sort"
	"time"
)

type sample struct {
	Route                                    string
	Clients, Seconds, IntervalMS             int
	Ready, Active, Errors, Closed, Responses int
	RPS                                      float64
	P95us, P99us                             int64
}
type user struct {
	net.Conn
	reader         *bufio.Reader
	times          []int64
	failed, closed bool
}

func (u *user) request(wire, expected []byte, deadline time.Time) bool {
	if u.SetDeadline(deadline) != nil {
		return false
	}
	if _, err := u.Write(wire); err != nil {
		return false
	}
	resp, err := http.ReadResponse(u.reader, nil)
	if err != nil {
		return false
	}
	data, err := io.ReadAll(resp.Body)
	resp.Body.Close()
	u.closed = resp.Close
	return err == nil && resp.StatusCode == 200 && bytes.Equal(data, expected)
}

func run(binary, route string, n, seconds, interval int) sample {
	s := sample{Route: route, Clients: n, Seconds: seconds, IntervalMS: interval}
	listener, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		panic(err)
	}
	address := listener.Addr().String()
	_, port, _ := net.SplitHostPort(address)
	listener.Close()
	cmd := exec.Command(binary)
	cmd.Env = append(os.Environ(), "KYNA_SERVER_HOST=127.0.0.1", "KYNA_SERVER_PORT="+port)
	cmd.Stderr = os.Stderr
	if err := cmd.Start(); err != nil {
		panic(err)
	}
	defer func() { cmd.Process.Kill(); cmd.Wait() }()
	wire := []byte("GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")
	expected := []byte("ok")
	if route == "echo" {
		expected = bytes.Repeat([]byte("x"), 65536)
		wire = append([]byte(fmt.Sprintf("POST /echo HTTP/1.1\r\nHost: localhost\r\nContent-Length: %d\r\n\r\n", len(expected))), expected...)
	}
	users := make([]*user, 0, n)
	deadline := time.Now().Add(5 * time.Second)
	first, err := net.DialTimeout("tcp4", address, time.Second)
	for err != nil && time.Now().Before(deadline) {
		time.Sleep(10 * time.Millisecond)
		first, err = net.DialTimeout("tcp4", address, time.Second)
	}
	if err != nil {
		s.Errors = n
		return s
	}
	// A blocked warmup must not let earlier connections expire before
	// measurement starts. Stagger dials and share one setup deadline.
	warm := make(chan *user, n)
	begin := time.Now()
	warmDeadline := begin.Add(3500 * time.Millisecond)
	for i := 0; i < n; i++ {
		go func(index int) {
			conn := first
			if index != 0 {
				time.Sleep(time.Until(begin.Add(time.Duration(index) * 200 * time.Microsecond)))
				dialer := net.Dialer{Timeout: time.Second, Deadline: warmDeadline}
				next, err := dialer.Dial("tcp4", address)
				if err != nil {
					warm <- nil
					return
				}
				conn = next
			}
			u := &user{Conn: conn, reader: bufio.NewReader(conn)}
			u.failed = !u.request(wire, expected, warmDeadline)
			warm <- u
		}(i)
	}
	for i := 0; i < n; i++ {
		u := <-warm
		if u == nil || u.failed {
			s.Errors++
			if u != nil {
				u.Close()
			}
		} else if u.closed {
			s.Closed++
			u.Close()
		} else {
			users = append(users, u)
		}
	}
	s.Ready = len(users)
	done := make(chan *user, n)
	start := time.Now().Add(100 * time.Millisecond)
	end := start.Add(time.Duration(seconds) * time.Second)
	step := time.Duration(interval) * time.Millisecond
	for i, u := range users {
		go func(u *user, i int) {
			next := start.Add(step * time.Duration(i) / time.Duration(len(users)))
			for next.Before(end) {
				time.Sleep(time.Until(next))
				before := time.Now()
				if !before.Before(end) {
					break
				}
				if !u.request(wire, expected, before.Add(3*time.Second)) {
					u.failed = true
					break
				}
				u.times = append(u.times, time.Since(before).Microseconds())
				if u.closed {
					break
				}
				if step == 0 {
					next = time.Now()
				} else {
					next = next.Add(step)
				}
			}
			done <- u
		}(u, i)
	}
	var all []int64
	for range users {
		u := <-done
		if u.failed {
			s.Errors++
		}
		if u.closed {
			s.Closed++
		}
		if len(u.times) > 0 {
			s.Active++
		}
		all = append(all, u.times...)
	}
	elapsed := time.Since(start).Seconds()
	for _, u := range users {
		u.Close()
	}
	sort.Slice(all, func(i, j int) bool { return all[i] < all[j] })
	s.Responses = len(all)
	if len(all) > 0 {
		s.RPS = float64(len(all)) / max(elapsed, float64(seconds))
		s.P95us = all[(95*len(all)-1)/100]
		s.P99us = all[(99*len(all)-1)/100]
	}
	return s
}

func main() {
	if len(os.Args) != 2 {
		log.Fatal("usage: capacity SERVER_BINARY")
	}
	out := json.NewEncoder(os.Stdout)
	record := func(s sample) {
		if err := out.Encode(s); err != nil {
			log.Fatal(err)
		}
		if s.Errors == s.Clients {
			log.Fatal("all clients failed, check server startup and response bodies")
		}
	}
	for _, n := range []int{1024, 1800, 2048, 2304} {
		record(run(os.Args[1], "health", n, 10, 1000))
	}
	for _, route := range []string{"health", "echo"} {
		for _, n := range []int{32, 128, 512, 1024, 1800} {
			record(run(os.Args[1], route, n, 4, 0))
		}
	}
}
