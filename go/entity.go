// Package entity generates pragmatic, friendly and efficient unique IDs.
//
// An Entity ID is a lowercase prefix, an underscore and an 11-character
// base62 body that encodes a 63-bit, time-ordered integer:
//
//	user_0JEZkG9znAe
//
// IDs with the same prefix sort lexicographically in creation order, the raw
// integer fits a signed BIGINT column, and the creation time, node and
// sequence can be read back with [Parse]. Secret IDs ([Secret]) append 22
// cryptographically random characters for use as API keys and other bearer
// tokens.
//
// The package-level functions use a lazily created default generator. Create
// your own with [New] to choose a node, a custom epoch or a test clock.
//
// In each new millisecond the sequence starts at a random value (0-4095)
// rather than 0, so two generators that happen to share a node number only
// collide if they also draw the same start in the same millisecond.
//
// The format is defined by the language-neutral specification at
// https://github.com/deliberatelygeneric/entity/blob/main/CONTRIBUTING.md#the-entity-standard.
package entity

import (
	"crypto/rand"
	"encoding/binary"
	"errors"
	"fmt"
	"os"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

// Version is the version of this package.
const Version = "1.2.1"

const (
	// Alphabet is the base62 alphabet, in ASCII order so that string order
	// equals numeric order.
	Alphabet = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"

	// DefaultEpoch is 2025-01-01T00:00:00Z in Unix milliseconds.
	DefaultEpoch int64 = 1_735_689_600_000

	TimestampBits = 41
	NodeBits      = 10
	SequenceBits  = 12

	MaxTimestamp int64 = 1<<TimestampBits - 1
	MaxNode            = 1<<NodeBits - 1
	MaxSequence        = 1<<SequenceBits - 1
	MaxValue     int64 = 1<<63 - 1

	// BodyLength is the length of the base62 body of a standard ID.
	BodyLength = 11
	// SecretLength is the number of random characters appended by Secret.
	SecretLength = 22
	// MaxPrefixLength is the longest allowed prefix.
	MaxPrefixLength = 32

	// NodeEnv is the environment variable consulted for the node ID when no
	// explicit node is given.
	NodeEnv = "ENTITY_NODE_ID"
)

// Sentinel errors, for use with errors.Is. Every error returned by this package
// wraps one of these, except a failure of the operating system's secure random
// source, which wraps that failure.
var (
	ErrInvalidPrefix    = errors.New("entity: invalid prefix")
	ErrInvalidID        = errors.New("entity: invalid ID")
	ErrInvalidValue     = errors.New("entity: value out of range")
	ErrInvalidNode      = errors.New("entity: invalid node")
	ErrInvalidEpoch     = errors.New("entity: invalid epoch")
	ErrClockBeforeEpoch = errors.New("entity: clock is before the epoch")
	ErrExhausted        = errors.New("entity: timestamp space exhausted for this epoch")
)

// decodeTable maps an ASCII byte to its base62 digit, or -1.
var decodeTable = func() (t [256]int8) {
	for i := range t {
		t[i] = -1
	}
	for i := 0; i < len(Alphabet); i++ {
		t[Alphabet[i]] = int8(i)
	}
	return t
}()

// Parsed holds the decoded parts of an Entity ID.
type Parsed struct {
	Prefix    string
	Value     int64 // the raw 63-bit integer
	Timestamp int64 // creation time in Unix milliseconds
	Node      int
	Sequence  int
	Secret    bool
}

// Time returns the creation time as a UTC time.Time.
func (p Parsed) Time() time.Time {
	return time.UnixMilli(p.Timestamp).UTC()
}

// --------------------------------------------------------------------------
// Encoding helpers
// --------------------------------------------------------------------------

// validPrefix reports whether s matches ^[a-z][a-z0-9]*(_[a-z0-9]+)*$ and is
// at most MaxPrefixLength bytes long.
func validPrefix(s string) bool {
	n := len(s)
	if n == 0 || n > MaxPrefixLength || s[0] < 'a' || s[0] > 'z' || s[n-1] == '_' {
		return false
	}
	prevUnderscore := false
	for i := 1; i < n; i++ {
		c := s[i]
		switch {
		case c >= 'a' && c <= 'z', c >= '0' && c <= '9':
			prevUnderscore = false
		case c == '_':
			if prevUnderscore {
				return false
			}
			prevUnderscore = true
		default:
			return false
		}
	}
	return true
}

func checkPrefix(prefix string) error {
	if !validPrefix(prefix) {
		return fmt.Errorf("%w: %q", ErrInvalidPrefix, prefix)
	}
	return nil
}

// encode62 writes v (which must be non-negative) as 11 base62 characters.
func encode62(dst *[BodyLength]byte, v int64) {
	u := uint64(v)
	for i := BodyLength - 1; i >= 0; i-- {
		dst[i] = Alphabet[u%62]
		u /= 62
	}
}

// decode62 decodes an 11-character body, rejecting bad characters and
// values above MaxValue.
func decode62(body string) (int64, error) {
	var v int64
	for i := 0; i < len(body); i++ {
		d := decodeTable[body[i]]
		if d < 0 {
			return 0, fmt.Errorf("%w: invalid character", ErrInvalidID)
		}
		if v > (MaxValue-int64(d))/62 {
			return 0, fmt.Errorf("%w: value overflows 63 bits", ErrInvalidID)
		}
		v = v*62 + int64(d)
	}
	return v, nil
}

// randPool recycles scratch buffers for random bytes so that Secret makes a
// single allocation (the returned string).
var randPool = sync.Pool{New: func() any { return new([SecretLength + 10]byte) }}

// appendRandom62 appends n uniformly random base62 characters to b.
func appendRandom62(b *strings.Builder, n int) error {
	buf := randPool.Get().(*[SecretLength + 10]byte)
	defer randPool.Put(buf)
	for n > 0 {
		if _, err := rand.Read(buf[:]); err != nil {
			return fmt.Errorf("entity: reading random bytes: %w", err)
		}
		for _, c := range buf {
			if c < 248 { // 248 = 62*4: rejection sampling avoids modulo bias
				b.WriteByte(Alphabet[c%62])
				if n--; n == 0 {
					break
				}
			}
		}
	}
	return nil
}

func build(prefix string, value int64, secretLen int) (string, error) {
	var body [BodyLength]byte
	encode62(&body, value)
	var b strings.Builder
	b.Grow(len(prefix) + 1 + BodyLength + secretLen)
	b.WriteString(prefix)
	b.WriteByte('_')
	b.Write(body[:])
	if secretLen > 0 {
		if err := appendRandom62(&b, secretLen); err != nil {
			return "", err
		}
	}
	return b.String(), nil
}

// Encode renders a stored 63-bit integer as an Entity ID string. The value
// must be in [0, MaxValue].
func Encode(prefix string, value int64) (string, error) {
	if err := checkPrefix(prefix); err != nil {
		return "", err
	}
	if value < 0 {
		return "", fmt.Errorf("%w: %d", ErrInvalidValue, value)
	}
	return build(prefix, value, 0)
}

// Decode returns the integer inside an ID of the type prefix: the inverse of
// Encode. Use it for an ID you were sent. Another type, a malformed ID and a
// secret ID are all ErrInvalidID, so each integer has exactly one accepted
// text. ErrInvalidPrefix is only about the prefix argument.
func Decode(prefix, id string) (int64, error) {
	if !validPrefix(prefix) {
		// Not echoed: with the arguments swapped, this is the ID.
		return 0, fmt.Errorf("%w: expected Decode(prefix, id)", ErrInvalidPrefix)
	}
	p, err := parse(id, DefaultEpoch)
	switch {
	case errors.Is(err, ErrInvalidPrefix):
		return 0, fmt.Errorf("%w: invalid prefix in ID", ErrInvalidID)
	case err != nil:
		return 0, err
	case p.Prefix != prefix:
		return 0, fmt.Errorf("%w: different prefix", ErrInvalidID)
	case p.Secret:
		return 0, fmt.Errorf("%w: expected a normal ID, got a secret ID", ErrInvalidID)
	}
	return p.Value, nil
}

func parse(id string, epoch int64) (Parsed, error) {
	sep := strings.LastIndexByte(id, '_')
	if sep < 0 {
		return Parsed{}, fmt.Errorf("%w: missing prefix separator", ErrInvalidID)
	}
	prefix, body := id[:sep], id[sep+1:]
	if !validPrefix(prefix) {
		// Not echoed: with stray text after a secret ID, this holds the secret.
		return Parsed{}, fmt.Errorf("%w: %w", ErrInvalidID, ErrInvalidPrefix)
	}
	var secret bool
	switch len(body) {
	case BodyLength:
	case BodyLength + SecretLength:
		secret = true
		for i := BodyLength; i < len(body); i++ {
			if decodeTable[body[i]] < 0 {
				return Parsed{}, fmt.Errorf("%w: invalid secret part", ErrInvalidID)
			}
		}
	default:
		return Parsed{}, fmt.Errorf("%w: invalid length", ErrInvalidID)
	}
	value, err := decode62(body[:BodyLength])
	if err != nil {
		return Parsed{}, err
	}
	return Parsed{
		Prefix:    prefix,
		Value:     value,
		Timestamp: value>>(NodeBits+SequenceBits) + epoch,
		Node:      int(value>>SequenceBits) & MaxNode,
		Sequence:  int(value) & MaxSequence,
		Secret:    secret,
	}, nil
}

func isValid(id string, epoch int64, prefix []string) bool {
	p, err := parse(id, epoch)
	if err != nil {
		return false
	}
	return len(prefix) == 0 || p.Prefix == prefix[0]
}

// Parse decodes an ID using DefaultEpoch. Errors wrap ErrInvalidID (and also
// ErrInvalidPrefix when the prefix is the problem).
func Parse(id string) (Parsed, error) { return parse(id, DefaultEpoch) }

// IsValid reports whether id is a well-formed Entity ID. If a prefix is given,
// the ID must also have exactly that prefix. Only the first prefix is used.
func IsValid(id string, prefix ...string) bool { return isValid(id, DefaultEpoch, prefix) }

func firstIDAt(t time.Time, epoch int64) (int64, error) {
	// Compared as times, because UnixMilli overflows for extreme years.
	if t.Before(time.UnixMilli(epoch)) || !t.Before(time.UnixMilli(epoch+MaxTimestamp).Add(time.Millisecond)) {
		return 0, fmt.Errorf("%w: time %s does not fit this epoch", ErrInvalidValue, t)
	}
	return (t.UnixMilli() - epoch) << (NodeBits + SequenceBits), nil
}

// FirstIDAt returns the smallest raw integer an ID created at t could have,
// for querying a time range on the primary key:
//
//	id >= FirstIDAt(start) AND id < FirstIDAt(end)
//
// t is floored to the millisecond. A time the default epoch can't represent
// returns ErrInvalidValue.
func FirstIDAt(t time.Time) (int64, error) { return firstIDAt(t, DefaultEpoch) }

// --------------------------------------------------------------------------
// Generator
// --------------------------------------------------------------------------

// Generator produces strictly increasing IDs for one node. It is safe for
// concurrent use. Create one with New.
type Generator struct {
	node  int64
	epoch int64
	clock func() int64

	// start, if non-nil, replaces the built-in sequence-start source.
	start func() int

	*counter
}

// counter is the last timestamp and sequence issued for one node.
type counter struct {
	mu       sync.Mutex
	last     int64
	sequence int64
	random   [2]byte // here only so that reading random bytes doesn't allocate
}

// counters holds a *counter for each node and epoch in use. Generators that
// share a node share its counter as well, so they never repeat each other's
// IDs. Entries stay for good: a generator created later must carry on from
// where the last one stopped.
var counters sync.Map

type counterKey struct{ node, epoch int64 }

func sharedCounter(node, epoch int64) *counter {
	c, _ := counters.LoadOrStore(counterKey{node, epoch}, &counter{last: -1})
	return c.(*counter)
}

// Option configures a Generator.
type Option func(*config) error

type config struct {
	node    int
	nodeSet bool
	epoch   int64
	clock   func() int64
	start   func() int
}

// WithNode sets the node ID (0-1023). Without it, the ENTITY_NODE_ID
// environment variable is used, or else a random node is chosen.
func WithNode(node int) Option {
	return func(c *config) error {
		if node < 0 || node > MaxNode {
			return fmt.Errorf("%w: must be 0-%d, got %d", ErrInvalidNode, MaxNode, node)
		}
		c.node, c.nodeSet = node, true
		return nil
	}
}

// maxEpoch keeps epoch + timestamp inside an int64.
const maxEpoch = MaxValue - MaxTimestamp

// WithEpoch sets a custom epoch in Unix milliseconds (0 to 2^63 - 2^41). IDs
// generated with a custom epoch must be parsed with the same generator's
// Parse method. The default is DefaultEpoch.
func WithEpoch(ms int64) Option {
	return func(c *config) error {
		if ms < 0 || ms > maxEpoch {
			return fmt.Errorf("%w: must be 0-%d, got %d", ErrInvalidEpoch, maxEpoch, ms)
		}
		c.epoch = ms
		return nil
	}
}

// WithClock sets the function returning the current Unix time in
// milliseconds, mainly for tests. A nil clock selects the system clock.
func WithClock(clock func() int64) Option {
	return func(c *config) error {
		c.clock = clock
		return nil
	}
}

// WithSequenceStart sets the function giving the sequence's starting value
// each time the clock moves on to a new millisecond, mainly for tests (use
// func() int { return 0 } for predictable IDs). It is called exactly once per
// new millisecond, under the generator's lock, and only its low 12 bits are
// used. A nil function selects the default, crypto/rand.
func WithSequenceStart(start func() int) Option {
	return func(c *config) error {
		c.start = start
		return nil
	}
}

func systemClock() int64 { return time.Now().UnixMilli() }

func nodeFromEnv() (int, bool, error) {
	raw := os.Getenv(NodeEnv)
	if raw == "" {
		return 0, false, nil
	}
	bad := func() (int, bool, error) {
		return 0, false, fmt.Errorf("%w: %s must be an integer 0-%d, got %q", ErrInvalidNode, NodeEnv, MaxNode, raw)
	}
	if len(raw) > 4 {
		return bad()
	}
	n := 0
	for i := 0; i < len(raw); i++ {
		c := raw[i]
		if c < '0' || c > '9' {
			return bad()
		}
		n = n*10 + int(c-'0')
	}
	if n > MaxNode {
		return bad()
	}
	return n, true, nil
}

func randomNode() (int, error) {
	var b [2]byte
	if _, err := rand.Read(b[:]); err != nil {
		return 0, fmt.Errorf("entity: reading random bytes: %w", err)
	}
	return (int(b[0])<<8 | int(b[1])) & MaxNode, nil
}

// New returns a Generator. Node selection, in order of precedence: WithNode,
// the ENTITY_NODE_ID environment variable (an invalid value is an error),
// then a cryptographically random node.
func New(opts ...Option) (*Generator, error) {
	c := config{epoch: DefaultEpoch}
	for _, opt := range opts {
		if err := opt(&c); err != nil {
			return nil, err
		}
	}
	if !c.nodeSet {
		n, ok, err := nodeFromEnv()
		if err != nil {
			return nil, err
		}
		if !ok {
			if n, err = randomNode(); err != nil {
				return nil, err
			}
		}
		c.node = n
	}
	g := &Generator{node: int64(c.node), epoch: c.epoch, clock: c.clock, start: c.start}
	if c.clock == nil && c.start == nil {
		g.counter = sharedCounter(g.node, g.epoch)
	} else {
		g.counter = &counter{last: -1} // its own, so tests stay predictable
	}
	if g.clock == nil {
		g.clock = systemClock
	}
	return g, nil
}

// Node returns the generator's node ID.
func (g *Generator) Node() int { return int(g.node) }

// Epoch returns the generator's epoch in Unix milliseconds.
func (g *Generator) Epoch() int64 { return g.epoch }

// NextID returns the next raw 63-bit integer, ideal for a BIGINT primary key.
// It never blocks: on sequence overflow or a clock moving backwards, the
// generator borrows the next millisecond, whose sequence starts at 0.
func (g *Generator) NextID() (int64, error) {
	g.mu.Lock()
	defer g.mu.Unlock()
	clock := g.clock()
	if clock < g.epoch {
		return 0, ErrClockBeforeEpoch
	}
	last, sequence := g.last, g.sequence+1
	if now := clock - g.epoch; now > last {
		if now > MaxTimestamp {
			return 0, ErrExhausted
		}
		start, err := g.nextStart()
		if err != nil {
			return 0, err
		}
		last, sequence = now, start
	} else if sequence > MaxSequence {
		last, sequence = last+1, 0
	}
	// Checked before saving, so a failed call leaves the state as it was.
	if last > MaxTimestamp {
		return 0, ErrExhausted
	}
	g.last, g.sequence = last, sequence
	return g.last<<(NodeBits+SequenceBits) | g.node<<SequenceBits | g.sequence, nil
}

// nextStart returns the sequence start for a new millisecond. The caller must
// hold g.mu.
func (g *Generator) nextStart() (int64, error) {
	if g.start != nil {
		return int64(g.start()) & MaxSequence, nil
	}
	// Read each time. Processes restored from one memory snapshot would all
	// repeat the output of a generator kept in memory.
	if _, err := rand.Read(g.random[:]); err != nil {
		return 0, fmt.Errorf("entity: reading random bytes: %w", err)
	}
	return int64(binary.LittleEndian.Uint16(g.random[:])) & MaxSequence, nil
}

// Generate returns a new ID such as "user_0JEZkG9znAe".
func (g *Generator) Generate(prefix string) (string, error) {
	if err := checkPrefix(prefix); err != nil {
		return "", err
	}
	v, err := g.NextID()
	if err != nil {
		return "", err
	}
	return build(prefix, v, 0)
}

// Secret returns a new ID with 22 extra cryptographically random characters
// (about 131 bits), for API keys, invite links and other bearer tokens. The
// creation time remains readable.
func (g *Generator) Secret(prefix string) (string, error) {
	if err := checkPrefix(prefix); err != nil {
		return "", err
	}
	v, err := g.NextID()
	if err != nil {
		return "", err
	}
	return build(prefix, v, SecretLength)
}

// Parse decodes an ID using this generator's epoch.
func (g *Generator) Parse(id string) (Parsed, error) { return parse(id, g.epoch) }

// IsValid reports whether id is well-formed (and has the prefix, if given).
func (g *Generator) IsValid(id string, prefix ...string) bool { return isValid(id, g.epoch, prefix) }

// FirstIDAt is like the package-level FirstIDAt, using this generator's epoch.
func (g *Generator) FirstIDAt(t time.Time) (int64, error) { return firstIDAt(t, g.epoch) }

// --------------------------------------------------------------------------
// Package-level convenience API
// --------------------------------------------------------------------------

var defaultGen atomic.Pointer[Generator]

// defaultGenerator creates the shared generator on first use. A failure, such
// as an invalid ENTITY_NODE_ID, is not cached, so the next call tries again.
func defaultGenerator() (*Generator, error) {
	if g := defaultGen.Load(); g != nil {
		return g, nil
	}
	g, err := New()
	if err != nil {
		return nil, err
	}
	if !defaultGen.CompareAndSwap(nil, g) {
		g = defaultGen.Load() // another goroutine got there first
	}
	return g, nil
}

// Generate returns a new ID from the default generator.
func Generate(prefix string) (string, error) {
	g, err := defaultGenerator()
	if err != nil {
		return "", err
	}
	return g.Generate(prefix)
}

// MustGenerate is like Generate but panics on error. It is intended for
// prefixes that are compile-time constants.
func MustGenerate(prefix string) string {
	id, err := Generate(prefix)
	if err != nil {
		panic(err)
	}
	return id
}

// Secret returns a new secret ID from the default generator.
func Secret(prefix string) (string, error) {
	g, err := defaultGenerator()
	if err != nil {
		return "", err
	}
	return g.Secret(prefix)
}

// NextID returns a new raw integer from the default generator.
func NextID() (int64, error) {
	g, err := defaultGenerator()
	if err != nil {
		return 0, err
	}
	return g.NextID()
}
