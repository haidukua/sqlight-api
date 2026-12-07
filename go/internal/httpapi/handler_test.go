package httpapi

import (
	"context"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"path/filepath"
	"strings"
	"testing"

	"sqlite-api/internal/profile"
	"sqlite-api/internal/sqlite"
)

func TestGuestLifecycle(t *testing.T) {
	dbPath := filepath.Join(t.TempDir(), "profiles.sqlite")
	h, closeDB := openHandler(t, dbPath)
	first, session := createGuest(t, h)
	if got := readProfile(t, request(h, "/profile", session), http.StatusOK); got != first {
		t.Fatalf("read profile = %+v, want %+v", got, first)
	}

	const newName = "Имя.abc_9"
	updated := readProfile(t, rename(h, session, newName), http.StatusOK)
	if updated.ID != first.ID || updated.Username != newName {
		t.Fatalf("updated profile = %+v, want ID %s and username %s", updated, first.ID, newName)
	}

	for _, invalid := range []string{"", "short", "invalid-name", "name１２３", strings.Repeat("a", 31)} {
		assertError(t, rename(h, session, invalid), http.StatusBadRequest)
	}
	if got := readProfile(t, request(h, "/profile", session), http.StatusOK); got != updated {
		t.Fatalf("profile after rejected changes = %+v, want %+v", got, updated)
	}

	assertError(t, request(h, "/profile", nil), http.StatusUnauthorized)
	assertError(t, rename(h, nil, "validName"), http.StatusUnauthorized)
	unknown := &http.Cookie{Name: session.Name, Value: strings.Repeat("0", 64)}
	assertError(t, request(h, "/profile", unknown), http.StatusUnauthorized)
	assertError(t, rename(h, unknown, "validName"), http.StatusUnauthorized)
	assertError(t, request(h, "/missing", session), http.StatusNotFound)

	closeDB()
	reopened, _ := openHandler(t, dbPath)
	if got := readProfile(t, request(reopened, "/profile", session), http.StatusOK); got != updated {
		t.Fatalf("profile after reopening database = %+v, want %+v", got, updated)
	}
}

func TestConcurrentUsernameConflict(t *testing.T) {
	h, _ := openHandler(t, filepath.Join(t.TempDir(), "profiles.sqlite"))
	first, firstSession := createGuest(t, h)
	second, secondSession := createGuest(t, h)
	if first.ID == second.ID || first.Username == second.Username || firstSession.Value == secondSession.Value {
		t.Fatal("created guests must have distinct IDs, usernames, and sessions")
	}

	const name = "SharedName"
	sessions := []*http.Cookie{firstSession, secondSession}
	original := []profileResponse{first, second}
	responses := make([]*http.Response, len(sessions))
	done := make(chan struct{}, len(sessions))
	for i, session := range sessions {
		go func(i int, session *http.Cookie) {
			responses[i] = rename(h, session, name)
			done <- struct{}{}
		}(i, session)
	}
	for range sessions {
		<-done
	}

	successes := 0
	for i, response := range responses {
		if response.StatusCode == http.StatusOK {
			successes++
			want := profileResponse{ID: original[i].ID, Username: name}
			if got := readProfile(t, response, http.StatusOK); got != want {
				t.Errorf("renamed profile = %+v, want %+v", got, want)
			}
			continue
		}
		assertError(t, response, http.StatusConflict)
		if got := readProfile(t, request(h, "/profile", sessions[i]), http.StatusOK); got != original[i] {
			t.Errorf("conflicting profile = %+v, want %+v", got, original[i])
		}
		if got := readProfile(t, rename(h, sessions[i], "sharedName"), http.StatusOK); got.Username != "sharedName" {
			t.Errorf("case-sensitive rename returned %+v", got)
		}
	}
	if successes != 1 {
		t.Fatalf("successful renames = %d, want 1", successes)
	}
}

func openHandler(t *testing.T, path string) (*Handler, func()) {
	t.Helper()
	repo, err := sqlite.Open(context.Background(), path)
	if err != nil {
		t.Fatal(err)
	}
	closed := false
	closeDB := func() {
		if !closed {
			closed = true
			if err := repo.Close(); err != nil {
				t.Error(err)
			}
		}
	}
	t.Cleanup(closeDB)
	return New(profile.NewService(repo), false), closeDB
}

func createGuest(t *testing.T, h *Handler) (profileResponse, *http.Cookie) {
	t.Helper()
	res := request(h, "/init", nil)
	guest := readProfile(t, res, http.StatusCreated)
	if _, err := profile.ParseUserId(guest.ID); err != nil {
		t.Fatalf("profile ID %q: %v", guest.ID, err)
	}
	if _, err := profile.NewUsername(guest.Username); err != nil {
		t.Fatalf("guest username %q: %v", guest.Username, err)
	}
	cookies := res.Cookies()
	if len(cookies) != 1 || cookies[0].Name != sessionCookie || !cookies[0].HttpOnly || cookies[0].Path != "/" {
		t.Fatalf("unexpected session cookie: %v", cookies)
	}
	return guest, cookies[0]
}

func rename(h *Handler, cookie *http.Cookie, username string) *http.Response {
	return request(h, "/profile/change-username?username="+url.QueryEscape(username), cookie)
}

func request(h *Handler, path string, cookie *http.Cookie) *http.Response {
	req := httptest.NewRequest(http.MethodGet, path, nil)
	if cookie != nil {
		req.AddCookie(cookie)
	}
	recorder := httptest.NewRecorder()
	h.ServeHTTP(recorder, req)
	return recorder.Result()
}

func readProfile(t *testing.T, response *http.Response, status int) profileResponse {
	t.Helper()
	var body profileResponse
	readJSON(t, response, status, &body)
	return body
}

func assertError(t *testing.T, response *http.Response, status int) {
	t.Helper()
	var body map[string]string
	readJSON(t, response, status, &body)
	if len(body) != 1 || body["error"] == "" {
		t.Fatalf("unexpected error response: %v", body)
	}
}

func readJSON(t *testing.T, response *http.Response, status int, body any) {
	t.Helper()
	defer response.Body.Close()
	if response.StatusCode != status {
		data, _ := io.ReadAll(response.Body)
		t.Fatalf("status = %d, want %d, body = %s", response.StatusCode, status, data)
	}
	if got := response.Header.Get("Content-Type"); got != "application/json" {
		t.Fatalf("Content-Type = %q, want application/json", got)
	}
	if err := json.NewDecoder(response.Body).Decode(body); err != nil {
		t.Fatal(err)
	}
}
