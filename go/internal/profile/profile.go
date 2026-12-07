package profile

import (
	"crypto/rand"
	"encoding/hex"
	"errors"
	"unicode"
)

var (
	ErrInvalidUserID   = errors.New("invalid UUID v4")
	ErrInvalidUsername = errors.New("username must be 6 to 30 characters and contain only letters, digits, dots, or underscores")
)

type UserId struct {
	bytes [16]byte
}

func NewUserId() (UserId, error) {
	var id UserId
	if _, err := rand.Read(id.bytes[:]); err != nil {
		return UserId{}, err
	}
	id.bytes[6] = id.bytes[6]&0x0f | 0x40
	id.bytes[8] = id.bytes[8]&0x3f | 0x80
	return id, nil
}

func ParseUserId(value string) (UserId, error) {
	if len(value) != 36 || value[8] != '-' || value[13] != '-' || value[18] != '-' || value[23] != '-' {
		return UserId{}, ErrInvalidUserID
	}
	compact := value[:8] + value[9:13] + value[14:18] + value[19:23] + value[24:]
	var id UserId
	if _, err := hex.Decode(id.bytes[:], []byte(compact)); err != nil {
		return UserId{}, ErrInvalidUserID
	}
	if id.bytes[6]>>4 != 4 || id.bytes[8]&0xc0 != 0x80 {
		return UserId{}, ErrInvalidUserID
	}
	return id, nil
}

func (id UserId) String() string {
	value := hex.EncodeToString(id.bytes[:])
	return value[:8] + "-" + value[8:12] + "-" + value[12:16] + "-" + value[16:20] + "-" + value[20:]
}

type Username struct {
	value string
}

func NewUsername(value string) (Username, error) {
	length := 0
	for _, char := range value {
		length++
		if length > 30 || !(unicode.IsLetter(char) || char >= '0' && char <= '9' || char == '.' || char == '_') {
			return Username{}, ErrInvalidUsername
		}
	}
	if length < 6 {
		return Username{}, ErrInvalidUsername
	}
	return Username{value: value}, nil
}

func (name Username) String() string { return name.value }

type Profile struct {
	id       UserId
	username Username
}

func New(id UserId, username Username) (Profile, error) {
	if id == (UserId{}) {
		return Profile{}, ErrInvalidUserID
	}
	profile := Profile{id: id}
	if err := profile.ChangeUsername(username); err != nil {
		return Profile{}, err
	}
	return profile, nil
}

func (p Profile) ID() UserId          { return p.id }
func (p Profile) Username() Username { return p.username }

func (p *Profile) ChangeUsername(username Username) error {
	if username == (Username{}) {
		return ErrInvalidUsername
	}
	p.username = username
	return nil
}
