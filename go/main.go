package main

import (
	"context"
	"errors"
	"flag"
	"fmt"
	"log"
	"net/http"
	"time"

	"sqlite-api/internal/httpapi"
	"sqlite-api/internal/profile"
	"sqlite-api/internal/sqlite"
)

func main() {
	addr := flag.String("addr", "127.0.0.1:8080", "HTTP listen address")
	dbPath := flag.String("db", "profiles.sqlite", "path to the SQLite database")
	secureCookie := flag.Bool("secure-cookie", false, "require HTTPS for the session cookie")
	flag.Parse()

	if err := run(*addr, *dbPath, *secureCookie); err != nil {
		log.Fatal(err)
	}
}

func run(addr, dbPath string, secureCookie bool) error {
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	repo, err := sqlite.Open(ctx, dbPath)
	cancel()
	if err != nil {
		return err
	}
	defer repo.Close()

	server := &http.Server{
		Addr:              addr,
		Handler:           httpapi.New(profile.NewService(repo), secureCookie),
		ReadHeaderTimeout: 5 * time.Second,
		WriteTimeout:      15 * time.Second,
		IdleTimeout:       60 * time.Second,
	}
	log.Printf("listening on %s", addr)
	if err := server.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
		return fmt.Errorf("serve HTTP: %w", err)
	}
	return nil
}
