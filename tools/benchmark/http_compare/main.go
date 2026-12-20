package main

import (
	"io"
	"log"
	"net/http"
	"os"
	"strconv"
	"strings"
)

func main() {
	http.DefaultTransport.(*http.Transport).MaxIdleConnsPerHost = 3
	large := strings.Repeat("x", 131072)
	http.HandleFunc("/small", func(w http.ResponseWriter, r *http.Request) { io.WriteString(w, "xx") })
	http.HandleFunc("/large", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Length", strconv.Itoa(len(large)))
		io.WriteString(w, large)
	})
	upstream := os.Getenv("UPSTREAM")
	http.HandleFunc("/health", func(w http.ResponseWriter, r *http.Request) {
		io.WriteString(w, "ready")
	})
	http.HandleFunc("/plain", func(w http.ResponseWriter, r *http.Request) {
		response, err := http.Get(upstream)
		if err != nil {
			http.Error(w, err.Error(), 502)
			return
		}
		defer response.Body.Close()
		body, err := io.ReadAll(response.Body)
		if err != nil {
			http.Error(w, err.Error(), 502)
			return
		}
		w.Header().Set("Content-Length", strconv.Itoa(len(body)))
		io.WriteString(w, string(body))
	})
	slots := make(chan struct{}, 3)
	bounded := http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		select {
		case slots <- struct{}{}:
			defer func() { <-slots }()
			http.DefaultServeMux.ServeHTTP(w, r)
		default:
			http.Error(w, "busy", 503)
		}
	})
	log.Fatal(http.ListenAndServe("127.0.0.1:"+os.Getenv("KYNA_SERVER_PORT"), bounded))
}
