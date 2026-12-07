package main

import "fmt"

func prime(n int64) bool {
	if n < 2 {
		return false
	}
	for d := int64(2); d*d <= n; d++ {
		if n%d == 0 {
			return false
		}
	}
	return true
}

func main() {
	count := 0
	for n := int64(2); n <= 50000; n++ {
		if prime(n) {
			count++
		}
	}
	fmt.Println(count)
}
