package main

import (
	"io"
	"log"
	"net/http"
	"os"
	"strconv"
)

func main() {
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
	log.Fatal(http.ListenAndServe("127.0.0.1:"+os.Getenv("KYNA_SERVER_PORT"), nil))
}
