package httpapi

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/parth-patel010/StorByte/services/api/internal/devices"
)

const (
	alice    = "11111111-1111-1111-1111-111111111111"
	bob      = "22222222-2222-2222-2222-222222222222"
	deviceID = "33333333-3333-3333-3333-333333333333"
)

// fakeStore records what the handlers pass to persistence.
type fakeStore struct {
	err                        error
	calls                      int
	userID, name, platform, id string
}

func (f *fakeStore) Register(_ context.Context, userID, name, platform string) (devices.Device, error) {
	f.calls++
	f.userID, f.name, f.platform = userID, name, platform
	return devices.Device{ID: deviceID, Name: name, Platform: platform}, f.err
}

func (f *fakeStore) List(_ context.Context, userID string) ([]devices.Device, error) {
	f.calls++
	f.userID = userID
	return []devices.Device{}, f.err
}

func (f *fakeStore) Revoke(_ context.Context, userID, id string) error {
	f.calls++
	f.userID, f.id = userID, id
	return f.err
}

func serve(store devices.Store, auth Authenticator, method, path, header, body string) *httptest.ResponseRecorder {
	r := &Router{mux: http.NewServeMux(), auth: auth, devices: store}
	r.routes()
	req := httptest.NewRequest(method, path, strings.NewReader(body))
	if header != "" {
		req.Header.Set("Authorization", header)
	}
	rr := httptest.NewRecorder()
	r.mux.ServeHTTP(rr, req)
	return rr
}

func TestDeviceRoutesRequireAuth(t *testing.T) {
	configured := NewDevTokenAuthenticator("secret", alice)
	for _, a := range []struct {
		name   string
		auth   Authenticator
		header string
	}{
		{"missing header", configured, ""},
		{"wrong token", configured, "Bearer nope"},
		{"wrong scheme", configured, "Basic secret"},
		{"no scheme", configured, "secret"},
		{"auth not configured", NewDevTokenAuthenticator("", ""), "Bearer "},
		{"token without user", NewDevTokenAuthenticator("secret", ""), "Bearer secret"},
		{"invalid user id", NewDevTokenAuthenticator("secret", "alice"), "Bearer secret"},
	} {
		for _, route := range []struct{ method, path string }{
			{http.MethodGet, "/devices"},
			{http.MethodPost, "/devices"},
			{http.MethodDelete, "/devices/" + deviceID},
		} {
			t.Run(a.name+"/"+route.method, func(t *testing.T) {
				store := &fakeStore{}
				rr := serve(store, a.auth, route.method, route.path, a.header, `{"name":"PC"}`)
				if rr.Code != http.StatusUnauthorized {
					t.Fatalf("status = %d, want 401", rr.Code)
				}
				if rr.Header().Get("WWW-Authenticate") != "Bearer" {
					t.Error("missing WWW-Authenticate challenge")
				}
				if store.calls != 0 {
					t.Error("unauthenticated request reached the store")
				}
			})
		}
	}
}

func TestRegisterDevice(t *testing.T) {
	auth := NewDevTokenAuthenticator("secret", alice)
	for _, tt := range []struct {
		name     string
		body     string
		storeErr error
		status   int
		platform string
	}{
		{name: "valid", body: `{"name":"  Work PC ","platform":"windows"}`, status: 201, platform: "windows"},
		{name: "default platform", body: `{"name":"Work PC"}`, status: 201, platform: "windows"},
		{name: "missing name", body: `{}`, status: 400},
		{name: "blank name", body: `{"name":"   "}`, status: 400},
		{name: "NUL in name", body: `{"name":"a\u0000b"}`, status: 400},
		{name: "long name", body: `{"name":"` + strings.Repeat("a", 101) + `"}`, status: 400},
		{name: "long platform", body: `{"name":"PC","platform":"` + strings.Repeat("a", 33) + `"}`, status: 400},
		{name: "caller-supplied user id", body: `{"name":"PC","userId":"` + bob + `"}`, status: 400},
		{name: "caller-supplied device id", body: `{"name":"PC","id":"` + deviceID + `"}`, status: 400},
		{name: "malformed", body: `{`, status: 400},
		{name: "empty", body: ``, status: 400},
		{name: "trailing value", body: `{"name":"PC"}{}`, status: 400},
		{name: "oversized", body: `{"name":"` + strings.Repeat("a", 5000) + `"}`, status: 413},
		{name: "unknown user", body: `{"name":"PC"}`, storeErr: devices.ErrUnknownUser, status: 401},
		{name: "store failure", body: `{"name":"PC"}`, storeErr: errors.New("password=hunter2"), status: 500},
	} {
		t.Run(tt.name, func(t *testing.T) {
			store := &fakeStore{err: tt.storeErr}
			rr := serve(store, auth, http.MethodPost, "/devices", "Bearer secret", tt.body)
			if rr.Code != tt.status {
				t.Fatalf("status = %d, want %d; body %s", rr.Code, tt.status, rr.Body)
			}
			if (tt.status == 400 || tt.status == 413) && store.calls != 0 {
				t.Error("invalid request reached the store")
			}
			if strings.Contains(rr.Body.String(), "hunter2") {
				t.Error("internal error details leaked to the client")
			}
			if tt.status == 201 {
				if store.userID != alice || store.name != "Work PC" || store.platform != tt.platform {
					t.Errorf("store got user=%q name=%q platform=%q", store.userID, store.name, store.platform)
				}
			}
		})
	}
}

func TestListDevices(t *testing.T) {
	store := &fakeStore{}
	auth := NewDevTokenAuthenticator("secret", alice)
	rr := serve(store, auth, http.MethodGet, "/devices?userId="+bob, "Bearer secret", "")
	if rr.Code != http.StatusOK || store.userID != alice {
		t.Fatalf("status = %d, user = %q; want 200 scoped to alice", rr.Code, store.userID)
	}
	var body map[string]json.RawMessage
	if err := json.Unmarshal(rr.Body.Bytes(), &body); err != nil || string(body["devices"]) != "[]" {
		t.Fatalf("unexpected body %s (%v)", rr.Body, err)
	}

	store.err = errors.New("boom")
	if rr := serve(store, auth, http.MethodGet, "/devices", "Bearer secret", ""); rr.Code != 500 {
		t.Fatalf("status = %d, want 500", rr.Code)
	}
}

func TestRevokeDevice(t *testing.T) {
	auth := NewDevTokenAuthenticator("secret", alice)
	for _, tt := range []struct {
		name, id string
		storeErr error
		status   int
		calls    int
	}{
		{"revoked", deviceID, nil, 204, 1},
		{"unknown or foreign", deviceID, devices.ErrNotFound, 404, 1},
		{"malformed id", "not-a-uuid", nil, 404, 0},
		{"store failure", deviceID, errors.New("boom"), 500, 1},
	} {
		t.Run(tt.name, func(t *testing.T) {
			store := &fakeStore{err: tt.storeErr}
			rr := serve(store, auth, http.MethodDelete, "/devices/"+tt.id, "Bearer secret", "")
			if rr.Code != tt.status || store.calls != tt.calls {
				t.Fatalf("status/calls = %d/%d, want %d/%d", rr.Code, store.calls, tt.status, tt.calls)
			}
			if tt.calls == 1 && (store.userID != alice || store.id != tt.id) {
				t.Errorf("store got user=%q id=%q", store.userID, store.id)
			}
		})
	}
}

func TestDeviceRoutesWithoutDatabase(t *testing.T) {
	rr := serve(nil, NewDevTokenAuthenticator("secret", alice), http.MethodGet, "/devices", "Bearer secret", "")
	if rr.Code != http.StatusServiceUnavailable {
		t.Fatalf("status = %d, want 503", rr.Code)
	}
}
