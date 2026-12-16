package httpapi

import (
	"encoding/json"
	"errors"
	"io"
	"log"
	"net/http"
	"regexp"
	"strings"
	"unicode/utf8"

	"github.com/parth-patel010/StorByte/services/api/internal/devices"
)

const (
	maxDeviceBodyBytes   = 4 << 10
	maxDeviceNameRunes   = 100
	maxPlatformNameRunes = 32
)

var uuidPattern = regexp.MustCompile(`^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$`)

type userHandler func(w http.ResponseWriter, req *http.Request, userID string)

// authenticated rejects anonymous requests before any parsing or database work.
func (r *Router) authenticated(next userHandler) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		userID, ok := r.auth.Authenticate(req)
		if !ok {
			writeUnauthorized(w)
			return
		}
		if r.devices == nil {
			writeError(w, http.StatusServiceUnavailable, "database unavailable")
			return
		}
		next(w, req, userID)
	}
}

func (r *Router) registerDevice(w http.ResponseWriter, req *http.Request, userID string) {
	var in struct {
		Name     string `json:"name"`
		Platform string `json:"platform"`
	}
	dec := json.NewDecoder(http.MaxBytesReader(w, req.Body, maxDeviceBodyBytes))
	// Unknown fields are errors, so a client cannot believe it set id or userId.
	dec.DisallowUnknownFields()
	if err := dec.Decode(&in); err != nil {
		writeDecodeError(w, err)
		return
	}
	if _, err := dec.Token(); !errors.Is(err, io.EOF) {
		writeDecodeError(w, err)
		return
	}

	name := strings.TrimSpace(in.Name)
	platform := strings.TrimSpace(in.Platform)
	if platform == "" {
		platform = "windows"
	}
	if !validLabel(name, maxDeviceNameRunes) {
		writeError(w, http.StatusBadRequest, "name is required, at most 100 characters")
		return
	}
	if !validLabel(platform, maxPlatformNameRunes) {
		writeError(w, http.StatusBadRequest, "platform must be at most 32 characters")
		return
	}

	d, err := r.devices.Register(req.Context(), userID, name, platform)
	switch {
	case errors.Is(err, devices.ErrUnknownUser):
		writeUnauthorized(w)
	case err != nil:
		writeInternalError(w, "register device", err)
	default:
		writeJSON(w, http.StatusCreated, d)
	}
}

func (r *Router) listDevices(w http.ResponseWriter, req *http.Request, userID string) {
	list, err := r.devices.List(req.Context(), userID)
	if err != nil {
		writeInternalError(w, "list devices", err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"devices": list})
}

func (r *Router) revokeDevice(w http.ResponseWriter, req *http.Request, userID string) {
	id := req.PathValue("id")
	if !uuidPattern.MatchString(id) {
		writeError(w, http.StatusNotFound, "device not found")
		return
	}
	err := r.devices.Revoke(req.Context(), userID, id)
	switch {
	case errors.Is(err, devices.ErrNotFound):
		writeError(w, http.StatusNotFound, "device not found")
	case err != nil:
		writeInternalError(w, "revoke device", err)
	default:
		w.WriteHeader(http.StatusNoContent)
	}
}

func validLabel(s string, maxRunes int) bool {
	// PostgreSQL TEXT cannot store NUL.
	return s != "" && utf8.RuneCountInString(s) <= maxRunes && !strings.ContainsRune(s, 0)
}

func writeDecodeError(w http.ResponseWriter, err error) {
	var tooLarge *http.MaxBytesError
	if errors.As(err, &tooLarge) {
		writeError(w, http.StatusRequestEntityTooLarge, "request body too large")
		return
	}
	writeError(w, http.StatusBadRequest, "body must be a single JSON object with name and optional platform")
}

func writeUnauthorized(w http.ResponseWriter) {
	w.Header().Set("WWW-Authenticate", "Bearer")
	writeError(w, http.StatusUnauthorized, "unauthorized")
}

func writeInternalError(w http.ResponseWriter, op string, err error) {
	log.Printf("%s: %v", op, err)
	writeError(w, http.StatusInternalServerError, "internal server error")
}

func writeError(w http.ResponseWriter, code int, msg string) {
	writeJSON(w, code, map[string]string{"error": msg})
}
