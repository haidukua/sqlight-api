package profile

import (
	"context"
	"crypto/rand"
	"encoding/hex"
	"errors"
	"fmt"
)

var (
	ErrInvalidSession = errors.New("missing or invalid session")
	ErrUsernameTaken  = errors.New("username is already taken")
)

type Repository interface {
	CreateGuest(context.Context, Profile, string) error
	FindBySession(context.Context, string) (Profile, error)
	Save(context.Context, Profile) error
}

type Service struct {
	repo Repository
}

func NewService(repo Repository) *Service { return &Service{repo: repo} }

const sessionBytes = 32

func (s *Service) CreateGuest(ctx context.Context) (Profile, string, error) {
	id, err := NewUserId()
	if err != nil {
		return Profile{}, "", fmt.Errorf("generate profile ID: %w", err)
	}
	var token [sessionBytes]byte
	if _, err := rand.Read(token[:]); err != nil {
		return Profile{}, "", fmt.Errorf("generate session: %w", err)
	}
	session := hex.EncodeToString(token[:])

	for attempt := 0; attempt < 5; attempt++ {
		var suffix [10]byte
		if _, err := rand.Read(suffix[:]); err != nil {
			return Profile{}, "", fmt.Errorf("generate guest name: %w", err)
		}
		username, err := NewUsername("guest_" + hex.EncodeToString(suffix[:]))
		if err != nil {
			return Profile{}, "", err
		}
		guest, err := New(id, username)
		if err != nil {
			return Profile{}, "", err
		}
		err = s.repo.CreateGuest(ctx, guest, session)
		if errors.Is(err, ErrUsernameTaken) {
			continue
		}
		if err != nil {
			return Profile{}, "", err
		}
		return guest, session, nil
	}
	return Profile{}, "", errors.New("could not generate a unique guest name")
}

func (s *Service) GetProfile(ctx context.Context, session string) (Profile, error) {
	if len(session) != hex.EncodedLen(sessionBytes) {
		return Profile{}, ErrInvalidSession
	}
	var token [sessionBytes]byte
	if _, err := hex.Decode(token[:], []byte(session)); err != nil {
		return Profile{}, ErrInvalidSession
	}
	return s.repo.FindBySession(ctx, session)
}

func (s *Service) ChangeUsername(ctx context.Context, session, value string) (Profile, error) {
	guest, err := s.GetProfile(ctx, session)
	if err != nil {
		return Profile{}, err
	}
	username, err := NewUsername(value)
	if err != nil {
		return Profile{}, err
	}
	if err := guest.ChangeUsername(username); err != nil {
		return Profile{}, err
	}
	if err := s.repo.Save(ctx, guest); err != nil {
		return Profile{}, err
	}
	return guest, nil
}
