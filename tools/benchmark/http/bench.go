// The same client process measures all three servers.
package main

import (
	"bytes"
	"context"
	"encoding/json"
	"flag"
	"io"
	"log"
	"net"
	"net/http"
	"os"
	"sort"
	"sync"
	"sync/atomic"
	"time"
)

func serve(address string) {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /health", func(w http.ResponseWriter, r *http.Request) {
		io.WriteString(w, "ok")
	})
	mux.HandleFunc("POST /echo", func(w http.ResponseWriter, r *http.Request) {
		data, err := io.ReadAll(r.Body)
		if err != nil {
			http.Error(w, "invalid body", 400)
			return
		}
		w.Write(data)
	})
	log.Fatal(http.ListenAndServe(address, mux))
}

func main() {
	clients := flag.Int("clients", 1, "parallel clients")
	count := flag.Int("count", 1000, "requests in the measured batch")
	route := flag.String("route", "health", "health or echo")
	keep := flag.Bool("keep", false, "reuse HTTP connections")
	server := flag.Bool("serve", false, "start the Go reference server")
	flag.Parse()
	address := "127.0.0.1:" + os.Getenv("KYNA_SERVER_PORT")
	if *server {
		serve(address)
		return
	}
	var connections atomic.Int64
	dialer := net.Dialer{Timeout: 5 * time.Second}
	transport := &http.Transport{
		DisableKeepAlives: !*keep, DisableCompression: true,
		MaxIdleConnsPerHost: *clients, MaxConnsPerHost: *clients,
		DialContext: func(ctx context.Context, network, addr string) (net.Conn, error) {
			connections.Add(1)
			return dialer.DialContext(ctx, network, addr)
		},
	}
	defer transport.CloseIdleConnections()
	client := http.Client{Transport: transport, Timeout: 5 * time.Second}
	url := "http://" + address + "/" + *route
	method := "GET"
	var body []byte
	expected := []byte("ok")
	if *route == "echo" {
		method = "POST"
		body = bytes.Repeat([]byte("x"), 65536)
		expected = body
	}
	request := func() {
		req, err := http.NewRequest(method, url, bytes.NewReader(body))
		if err != nil {
			log.Fatal(err)
		}
		resp, err := client.Do(req)
		if err != nil {
			log.Fatal(err)
		}
		data, err := io.ReadAll(resp.Body)
		resp.Body.Close()
		if err != nil || resp.StatusCode != 200 || !bytes.Equal(data, expected) {
			log.Fatalf("unexpected response %d, %d bytes, %v", resp.StatusCode, len(data), err)
		}
	}
	run := func(n int, measured bool) {
		latencies := make([]int64, n)
		var wg sync.WaitGroup
		beforeDials := connections.Load()
		start := time.Now()
		for worker := 0; worker < *clients; worker++ {
			wg.Add(1)
			go func(offset int) {
				defer wg.Done()
				for i := offset; i < n; i += *clients {
					before := time.Now()
					request()
					latencies[i] = time.Since(before).Microseconds()
				}
			}(worker)
		}
		wg.Wait()
		elapsed := time.Since(start)
		sort.Slice(latencies, func(i, j int) bool { return latencies[i] < latencies[j] })
		if measured {
			dials := connections.Load() - beforeDials
			if (*keep && dials > int64(*clients)) || (!*keep && dials != int64(n)) {
				log.Fatalf("unexpected connection count: %d", dials)
			}
			json.NewEncoder(os.Stdout).Encode(map[string]any{"connections": dials, "requests": n, "rps": float64(n) / elapsed.Seconds(), "p95_us": latencies[(95*n-1)/100]})
		}
	}
	run(80, false)
	run(*count, true)
}
