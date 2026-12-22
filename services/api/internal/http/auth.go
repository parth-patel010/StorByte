package httpapi

import (
	"crypto/sha256"
	"crypto/subtle"
	"net/http"
	"strings"
)

// Authenticator resolves the user ID behind a request. Handlers take the user
// ID from here and nowhere else.
type Authenticator interface {
	Authenticate(req *http.Request) (userID string, ok bool)
}

// denyAll is the default until an Authenticator is configured: fail closed.
type denyAll struct{}

func (denyAll) Authenticate(*http.Request) (string, bool) { return "", false }

type devTokenAuth struct {
	tokenHash [sha256.Size]byte
	userID    string
}

// NewDevTokenAuthenticator is a placeholder for local development until
// /auth/* is implemented. It maps one static bearer token to one user ID.
// If either value is empty, all requests are rejected.
func NewDevTokenAuthenticator(token, userID string) Authenticator {
	if token == "" || !uuidPattern.MatchString(userID) {
		return denyAll{}
	}
	return devTokenAuth{tokenHash: sha256.Sum256([]byte(token)), userID: userID}
}

func (a devTokenAuth) Authenticate(req *http.Request) (string, bool) {
	scheme, token, found := strings.Cut(req.Header.Get("Authorization"), " ")
	if !found || !strings.EqualFold(scheme, "Bearer") {
		return "", false
	}
	got := sha256.Sum256([]byte(token))
	if subtle.ConstantTimeCompare(got[:], a.tokenHash[:]) != 1 {
		return "", false
	}
	return a.userID, true
}
