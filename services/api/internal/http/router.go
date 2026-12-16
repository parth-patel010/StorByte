package httpapi

import (
	"context"
	"encoding/json"
	"net/http"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"
	"github.com/parth-patel010/StorByte/services/api/internal/devices"
)

type databasePinger interface {
	Ping(context.Context) error
}

type Router struct {
	pool    databasePinger
	devices devices.Store
	auth    Authenticator
	mux     *http.ServeMux
}

// NewRouter builds the API handler. A nil auth rejects all authenticated routes.
func NewRouter(pool *pgxpool.Pool, auth Authenticator) http.Handler {
	if auth == nil {
		auth = denyAll{}
	}
	r := &Router{mux: http.NewServeMux(), auth: auth}
	// A typed nil pool must remain a nil interface during degraded startup.
	if pool != nil {
		r.pool = pool
		r.devices = devices.NewPostgresStore(pool)
	}
	r.routes()
	return r.mux
}

func (r *Router) routes() {
	r.mux.HandleFunc("GET /health", r.health)
	r.mux.HandleFunc("POST /auth/register", r.notImplemented)
	r.mux.HandleFunc("POST /auth/login", r.notImplemented)
	r.mux.HandleFunc("GET /user", r.notImplemented)
	r.mux.HandleFunc("GET /devices", r.authenticated(r.listDevices))
	r.mux.HandleFunc("POST /devices", r.authenticated(r.registerDevice))
	r.mux.HandleFunc("DELETE /devices/{id}", r.authenticated(r.revokeDevice))
	r.mux.HandleFunc("GET /license", r.notImplemented)
	r.mux.HandleFunc("POST /license/activate", r.notImplemented)
}

func (r *Router) health(w http.ResponseWriter, req *http.Request) {
	status := "ok"
	dbOK := false
	if r.pool != nil {
		if err := r.pool.Ping(req.Context()); err == nil {
			dbOK = true
		} else {
			status = "degraded"
		}
	} else {
		status = "degraded"
	}
	writeJSON(w, http.StatusOK, map[string]any{
		"status":    status,
		"service":   "storbyte-api",
		"time":      time.Now().UTC().Format(time.RFC3339),
		"database":  dbOK,
		"fileProxy": false,
	})
}

func (r *Router) notImplemented(w http.ResponseWriter, _ *http.Request) {
	writeJSON(w, http.StatusNotImplemented, map[string]string{
		"error": "not implemented in Phase 1 prototype scaffold",
	})
}

func writeJSON(w http.ResponseWriter, code int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(code)
	_ = json.NewEncoder(w).Encode(v)
}
