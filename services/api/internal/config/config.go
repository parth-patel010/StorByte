package config

import "os"

type Config struct {
        Addr        string
        DatabaseURL string
        // Placeholder auth for local development until /auth/* exists.
        DevAuthToken  string
        DevAuthUserID string
}

func Load() Config {
        addr := os.Getenv("STORBYTE_API_ADDR")
        if addr == "" {
                addr = ":8080"
        }
        dbURL := os.Getenv("DATABASE_URL")
        if dbURL == "" {
                dbURL = "postgres://storbyte:storbyte@localhost:5432/storbyte?sslmode=disable"
        }
        return Config{
                Addr:          addr,
                DatabaseURL:   dbURL,
                DevAuthToken:  os.Getenv("STORBYTE_DEV_AUTH_TOKEN"),
                DevAuthUserID: os.Getenv("STORBYTE_DEV_AUTH_USER_ID"),
        }
}
