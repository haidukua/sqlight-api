package httpapi

import (
	"encoding/json"
	"errors"
	"log"
	"net/http"

	"sqlite-api/internal/profile"
)

const sessionCookie = "session"

type Handler struct {
	profiles      *profile.Service
	secureCookies bool
}

func New(profiles *profile.Service, secureCookies bool) *Handler {
	return &Handler{profiles: profiles, secureCookies: secureCookies}
}

func (h *Handler) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Cache-Control", "no-store")
	var action http.HandlerFunc
	switch r.URL.EscapedPath() {
	case "/init":
		action = h.createGuest
	case "/profile":
		action = h.getProfile
	case "/profile/change-username":
		action = h.changeUsername
	default:
		writeError(w, http.StatusNotFound, "route not found")
		return
	}
	if r.Method != http.MethodGet {
		w.Header().Set("Allow", http.MethodGet)
		writeError(w, http.StatusMethodNotAllowed, "method not allowed")
		return
	}
	action(w, r)
}

func (h *Handler) createGuest(w http.ResponseWriter, r *http.Request) {
	guest, session, err := h.profiles.CreateGuest(r.Context())
	if err != nil {
		handleError(w, err)
		return
	}
	http.SetCookie(w, &http.Cookie{
		Name:     sessionCookie,
		Value:    session,
		Path:     "/",
		HttpOnly: true,
		Secure:   h.secureCookies || r.TLS != nil,
		SameSite: http.SameSiteStrictMode,
	})
	writeProfile(w, http.StatusCreated, guest)
}

func (h *Handler) getProfile(w http.ResponseWriter, r *http.Request) {
	guest, err := h.profiles.GetProfile(r.Context(), sessionFrom(r))
	if err != nil {
		handleError(w, err)
		return
	}
	writeProfile(w, http.StatusOK, guest)
}

func (h *Handler) changeUsername(w http.ResponseWriter, r *http.Request) {
	guest, err := h.profiles.ChangeUsername(r.Context(), sessionFrom(r), r.URL.Query().Get("username"))
	if err != nil {
		handleError(w, err)
		return
	}
	writeProfile(w, http.StatusOK, guest)
}

func sessionFrom(r *http.Request) string {
	cookie, err := r.Cookie(sessionCookie)
	if err != nil {
		return ""
	}
	return cookie.Value
}

type profileResponse struct {
	ID       string `json:"id"`
	Username string `json:"username"`
}

func writeProfile(w http.ResponseWriter, status int, guest profile.Profile) {
	writeJSON(w, status, profileResponse{ID: guest.ID().String(), Username: guest.Username().String()})
}

func handleError(w http.ResponseWriter, err error) {
	switch {
	case errors.Is(err, profile.ErrInvalidSession):
		writeError(w, http.StatusUnauthorized, profile.ErrInvalidSession.Error())
	case errors.Is(err, profile.ErrInvalidUsername):
		writeError(w, http.StatusBadRequest, profile.ErrInvalidUsername.Error())
	case errors.Is(err, profile.ErrUsernameTaken):
		writeError(w, http.StatusConflict, profile.ErrUsernameTaken.Error())
	default:
		log.Printf("profile request failed: %v", err)
		writeError(w, http.StatusInternalServerError, "internal server error")
	}
}

func writeError(w http.ResponseWriter, status int, message string) {
	writeJSON(w, status, map[string]string{"error": message})
}

func writeJSON(w http.ResponseWriter, status int, body any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	if err := json.NewEncoder(w).Encode(body); err != nil {
		log.Printf("write JSON response: %v", err)
	}
}
