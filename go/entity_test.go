package entity

import (
	"crypto/rand"
	"encoding/json"
	"errors"
	"os"
	"sort"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"
)

type vectorFile struct {
	Version  int    `json:"version"`
	Epoch    int64  `json:"epoch"`
	MaxValue string `json:"max_value"`
	Valid    []struct {
		ID        string `json:"id"`
		Prefix    string `json:"prefix"`
		Value     string `json:"value"`
		Timestamp int64  `json:"timestamp"`
		Node      int    `json:"node"`
		Sequence  int    `json:"sequence"`
		Secret    bool   `json:"secret"`
	} `json:"valid"`
	Invalid         []string `json:"invalid"`
	InvalidPrefixes []string `json:"invalid_prefixes"`
	DecodeErrors    []struct {
		Reason string `json:"reason"`
		Prefix string `json:"prefix"`
		ID     string `json:"id"`
		Error  string `json:"error"`
	} `json:"decode_errors"`
	Base62 []struct {
		Value   string `json:"value"`
		Encoded string `json:"encoded"`
	} `json:"base62"`
	FirstIDs []struct {
		Timestamp int64  `json:"timestamp"`
		Value     string `json:"value"`
	} `json:"first_ids"`
	InvalidTimestamps []int64 `json:"invalid_timestamps"`
	Generation        struct {
		Node           int      `json:"node"`
		Clock          []int64  `json:"clock"`
		SequenceStarts []int    `json:"sequence_starts"`
		Values         []string `json:"values"`
	} `json:"generation"`
}

func loadVectors(t testing.TB) vectorFile {
	t.Helper()
	raw, err := os.ReadFile("../spec/vectors.json")
	if errors.Is(err, os.ErrNotExist) && os.Getenv("CI") == "" {
		t.Skip("spec/vectors.json is only in the repository, not in the published module")
	}
	if err != nil {
		t.Fatalf("reading vectors: %v", err)
	}
	var v vectorFile
	if err := json.Unmarshal(raw, &v); err != nil {
		t.Fatalf("decoding vectors: %v", err)
	}
	return v
}

func mustInt(t testing.TB, s string) int64 {
	t.Helper()
	n, err := strconv.ParseInt(s, 10, 64)
	if err != nil {
		t.Fatalf("bad int %q: %v", s, err)
	}
	return n
}

func mustNew(t testing.TB, opts ...Option) *Generator {
	t.Helper()
	g, err := New(opts...)
	if err != nil {
		t.Fatalf("New: %v", err)
	}
	return g
}

func fixed(ms int64) func() int64 { return func() int64 { return ms } }

// zero is a sequence-start source that always starts at 0.
func zero() int { return 0 }

// stepping returns a clock that moves on one millisecond per call.
func stepping() func() int64 {
	ms := DefaultEpoch
	return func() int64 { ms++; return ms }
}

// --------------------------------------------------------------------------
// Shared cross-language vectors
// --------------------------------------------------------------------------

func TestVectorsHeader(t *testing.T) {
	v := loadVectors(t)
	if v.Version != 1 || v.Epoch != DefaultEpoch || mustInt(t, v.MaxValue) != MaxValue {
		t.Fatalf("unexpected header: %d %d %s", v.Version, v.Epoch, v.MaxValue)
	}
}

func TestValidVectors(t *testing.T) {
	for _, v := range loadVectors(t).Valid {
		v := v
		t.Run(v.ID, func(t *testing.T) {
			p, err := Parse(v.ID)
			if err != nil {
				t.Fatalf("Parse: %v", err)
			}
			want := Parsed{v.Prefix, mustInt(t, v.Value), v.Timestamp, v.Node, v.Sequence, v.Secret}
			if p != want {
				t.Fatalf("got %+v, want %+v", p, want)
			}
			if !IsValid(v.ID) || !IsValid(v.ID, v.Prefix) || IsValid(v.ID, "other") {
				t.Fatal("IsValid mismatch")
			}
			if !v.Secret {
				s, err := Encode(v.Prefix, want.Value)
				if err != nil || s != v.ID {
					t.Fatalf("Encode = %q, %v; want %q", s, err, v.ID)
				}
			}
		})
	}
}

func TestDecodeVectors(t *testing.T) {
	vectors := loadVectors(t)
	for _, v := range vectors.Valid {
		if v.Secret {
			continue
		}
		if n, err := Decode(v.Prefix, v.ID); err != nil || n != mustInt(t, v.Value) {
			t.Errorf("Decode(%q, %q) = %d, %v; want %s", v.Prefix, v.ID, n, err, v.Value)
		}
	}
	if len(vectors.DecodeErrors) == 0 {
		t.Fatal("no decode_errors vectors")
	}
	for _, v := range vectors.DecodeErrors {
		n, err := Decode(v.Prefix, v.ID)
		// Only one of the two: a caller can tell its own mistake from a bad ID.
		if errors.Is(err, ErrInvalidID) != (v.Error == "invalid_id") || errors.Is(err, ErrInvalidPrefix) != (v.Error == "invalid_prefix") {
			t.Errorf("%s: err = %v, want %s", v.Reason, err, v.Error)
		} else if strings.Contains(err.Error(), "0JEZkG9znA") || n != 0 {
			t.Errorf("%s: Decode leaks the ID: %d, %v", v.Reason, n, err)
		}
	}
}

func TestInvalidVectors(t *testing.T) {
	for _, s := range loadVectors(t).Invalid {
		s := s
		t.Run(s, func(t *testing.T) {
			_, err := Parse(s)
			if !errors.Is(err, ErrInvalidID) {
				t.Fatalf("Parse(%q) err = %v, want ErrInvalidID", s, err)
			}
			if strings.Contains(err.Error(), "0123456789ABCDEFGHIJ") {
				t.Fatalf("error leaks the secret part: %v", err)
			}
			if IsValid(s) {
				t.Fatalf("IsValid(%q) = true", s)
			}
		})
	}
}

func TestInvalidPrefixes(t *testing.T) {
	g := mustNew(t, WithNode(0))
	for _, p := range loadVectors(t).InvalidPrefixes {
		p := p
		t.Run(p, func(t *testing.T) {
			if _, err := g.Generate(p); !errors.Is(err, ErrInvalidPrefix) {
				t.Errorf("Generate: %v", err)
			}
			if _, err := g.Secret(p); !errors.Is(err, ErrInvalidPrefix) {
				t.Errorf("Secret: %v", err)
			}
			if _, err := Encode(p, 1); !errors.Is(err, ErrInvalidPrefix) {
				t.Errorf("Encode: %v", err)
			}
		})
	}
}

func TestBase62Vectors(t *testing.T) {
	for _, v := range loadVectors(t).Base62 {
		n := mustInt(t, v.Value)
		s, err := Encode("x", n)
		if err != nil || s != "x_"+v.Encoded {
			t.Errorf("Encode(%d) = %q, %v; want x_%s", n, s, err, v.Encoded)
		}
		p, err := Parse("x_" + v.Encoded)
		if err != nil || p.Value != n {
			t.Errorf("Parse(x_%s) = %d, %v; want %d", v.Encoded, p.Value, err, n)
		}
	}
}

func TestFirstIDVectors(t *testing.T) {
	vectors := loadVectors(t)
	if len(vectors.FirstIDs) == 0 || len(vectors.InvalidTimestamps) == 0 {
		t.Fatal("no first_ids vectors")
	}
	for _, v := range vectors.FirstIDs {
		n, err := FirstIDAt(time.UnixMilli(v.Timestamp).Add(999 * time.Microsecond)) // floored
		if err != nil || n != mustInt(t, v.Value) {
			t.Errorf("FirstIDAt(%d) = %d, %v; want %s", v.Timestamp, n, err, v.Value)
		}
		s, _ := Encode("x", n)
		if p, err := Parse(s); err != nil || p.Timestamp != v.Timestamp || p.Node != 0 || p.Sequence != 0 {
			t.Errorf("Parse(%q) = %+v, %v", s, p, err)
		}
	}
	for _, ms := range vectors.InvalidTimestamps {
		if _, err := FirstIDAt(time.UnixMilli(ms)); !errors.Is(err, ErrInvalidValue) {
			t.Errorf("FirstIDAt(%d) err = %v", ms, err)
		}
	}
	// Far outside what UnixMilli can represent.
	for _, when := range []time.Time{{}, time.Unix(1<<60, 0), time.Unix(-1<<60, 0)} {
		if _, err := FirstIDAt(when); !errors.Is(err, ErrInvalidValue) {
			t.Errorf("FirstIDAt(%v) err = %v", when.Unix(), err)
		}
	}
}

func TestFirstIDAtUsesGeneratorEpoch(t *testing.T) {
	g := mustNew(t, WithNode(1), WithEpoch(1000), WithClock(fixed(1005)), WithSequenceStart(zero))
	lo, err := g.FirstIDAt(time.UnixMilli(1005))
	if err != nil || lo != 5<<22 {
		t.Fatalf("lo = %d, %v", lo, err)
	}
	hi, _ := g.FirstIDAt(time.UnixMilli(1006))
	if id, err := g.NextID(); err != nil || id < lo || id >= hi {
		t.Fatalf("id %d not in [%d, %d): %v", id, lo, hi, err)
	}
	if _, err := g.FirstIDAt(time.UnixMilli(999)); !errors.Is(err, ErrInvalidValue) {
		t.Fatalf("err = %v", err)
	}
}

func TestGenerationVector(t *testing.T) {
	gen := loadVectors(t).Generation
	i, k := 0, 0
	g := mustNew(t, WithNode(gen.Node),
		WithClock(func() int64 { i++; return gen.Clock[i-1] }),
		WithSequenceStart(func() int { k++; return gen.SequenceStarts[k-1] }))
	for j, want := range gen.Values {
		v, err := g.NextID()
		if err != nil {
			t.Fatal(err)
		}
		if strconv.FormatInt(v, 10) != want {
			t.Fatalf("value %d = %d, want %s", j, v, want)
		}
	}
	if i != len(gen.Clock) || k != len(gen.SequenceStarts) {
		t.Fatalf("consumed %d/%d clock ticks and %d/%d sequence starts",
			i, len(gen.Clock), k, len(gen.SequenceStarts))
	}
}

// --------------------------------------------------------------------------
// Generator behaviour
// --------------------------------------------------------------------------

func isBase62(s string) bool {
	for i := 0; i < len(s); i++ {
		if !strings.ContainsRune(Alphabet, rune(s[i])) {
			return false
		}
	}
	return true
}

func TestGenerateShape(t *testing.T) {
	id, err := Generate("user")
	if err != nil {
		t.Fatal(err)
	}
	prefix, body, _ := strings.Cut(id, "_")
	if prefix != "user" || len(body) != BodyLength || !isBase62(body) {
		t.Fatalf("bad shape %q", id)
	}
	if id2 := MustGenerate("user"); id2 <= id {
		t.Fatalf("not increasing: %q then %q", id, id2)
	}
}

func TestMustGeneratePanics(t *testing.T) {
	defer func() {
		if r := recover(); r == nil {
			t.Fatal("expected panic")
		} else if err, ok := r.(error); !ok || !errors.Is(err, ErrInvalidPrefix) {
			t.Fatalf("panic value %v", r)
		}
	}()
	MustGenerate("Bad")
}

func TestSecretShapeAndRandomness(t *testing.T) {
	a, err := Secret("api_key")
	if err != nil {
		t.Fatal(err)
	}
	b, _ := Secret("api_key")
	if a == b || len(a) != len("api_key_")+BodyLength+SecretLength {
		t.Fatalf("bad secrets %q %q", a, b)
	}
	p, err := Parse(a)
	if err != nil || p.Prefix != "api_key" || !p.Secret {
		t.Fatalf("Parse = %+v, %v", p, err)
	}
	if a[len(a)-SecretLength:] == b[len(b)-SecretLength:] || !isBase62(a[len(a)-SecretLength:]) {
		t.Fatal("secret parts not random base62")
	}
}

func TestSecretAlphabetIsUniformish(t *testing.T) {
	g := mustNew(t, WithNode(0))
	counts := map[byte]int{}
	const n = 3000
	for i := 0; i < n; i++ {
		s, err := g.Secret("k")
		if err != nil {
			t.Fatal(err)
		}
		for _, c := range []byte(s[len(s)-SecretLength:]) {
			counts[c]++
		}
	}
	expected := float64(n*SecretLength) / 62
	if len(counts) != 62 {
		t.Fatalf("saw %d distinct characters", len(counts))
	}
	for c, k := range counts {
		if float64(k) < 0.8*expected || float64(k) > 1.2*expected {
			t.Errorf("char %q count %d, expected ~%.0f", c, k, expected)
		}
	}
}

func TestParseFieldsRoundTrip(t *testing.T) {
	now := DefaultEpoch + 1234567
	g := mustNew(t, WithNode(77), WithClock(fixed(now)), WithSequenceStart(zero))
	id, err := g.Generate("order")
	if err != nil {
		t.Fatal(err)
	}
	p, err := g.Parse(id)
	if err != nil {
		t.Fatal(err)
	}
	if p.Prefix != "order" || p.Timestamp != now || p.Node != 77 || p.Sequence != 0 || p.Secret {
		t.Fatalf("got %+v", p)
	}
	if !p.Time().Equal(time.UnixMilli(now)) || p.Time().Location() != time.UTC {
		t.Fatalf("Time() = %v", p.Time())
	}
	if g.Node() != 77 || g.Epoch() != DefaultEpoch {
		t.Fatalf("Node/Epoch = %d/%d", g.Node(), g.Epoch())
	}
	if !g.IsValid(id, "order") || g.IsValid(id, "user") || g.IsValid("nope") {
		t.Fatal("Generator.IsValid mismatch")
	}
}

func TestSequenceIncrementsWithinMillisecond(t *testing.T) {
	g := mustNew(t, WithNode(1), WithClock(fixed(DefaultEpoch+5)), WithSequenceStart(zero))
	for i := 0; i < 10; i++ {
		v, _ := g.NextID()
		if int(v)&MaxSequence != i {
			t.Fatalf("seq %d = %d", i, int(v)&MaxSequence)
		}
	}
}

func TestSequenceOverflowBorrowsNextMillisecond(t *testing.T) {
	g := mustNew(t, WithNode(1), WithClock(fixed(DefaultEpoch+5)), WithSequenceStart(zero))
	ids := make([]int64, 4096*3+1)
	start := time.Now()
	for i := range ids {
		v, err := g.NextID()
		if err != nil {
			t.Fatal(err)
		}
		if i > 0 && v <= ids[i-1] {
			t.Fatalf("not strictly increasing at %d", i)
		}
		ids[i] = v
	}
	if time.Since(start) > time.Second {
		t.Fatal("generator appears to block")
	}
	s, _ := Encode("x", ids[len(ids)-1])
	last, _ := g.Parse(s)
	if last.Timestamp != DefaultEpoch+8 || last.Sequence != 0 {
		t.Fatalf("last = %+v", last)
	}
}

func TestSequenceStartsRandomlyInEachNewMillisecond(t *testing.T) {
	g := mustNew(t, WithNode(1), WithClock(stepping()))
	seen := map[int]bool{}
	lo, hi := MaxSequence, 0
	for i := 0; i < 4000; i++ {
		v, err := g.NextID()
		if err != nil {
			t.Fatal(err)
		}
		s := int(v) & MaxSequence
		seen[s] = true
		lo, hi = min(lo, s), max(hi, s)
	}
	// About 2,500 distinct values are expected out of 4,096.
	if len(seen) <= 2000 || lo >= 200 || hi <= 3900 {
		t.Fatalf("distinct=%d min=%d max=%d", len(seen), lo, hi)
	}
}

func TestSequenceStartDrawnOnlyWhenClockMovesOn(t *testing.T) {
	calls := 0
	ms := DefaultEpoch + 1
	g := mustNew(t, WithNode(1), WithClock(func() int64 { return ms }),
		WithSequenceStart(func() int { calls++; return 100 }))
	for i := 0; i < 3; i++ {
		v, _ := g.NextID()
		if int(v)&MaxSequence != 100+i {
			t.Fatalf("seq %d = %d", i, int(v)&MaxSequence)
		}
	}
	ms-- // clock goes backwards: no new draw
	_, _ = g.NextID()
	ms += 2 // new millisecond: one new draw
	_, _ = g.NextID()
	if calls != 2 {
		t.Fatalf("start called %d times, want 2", calls)
	}
}

func TestBorrowedMillisecondStartsAtZero(t *testing.T) {
	g := mustNew(t, WithNode(1), WithClock(fixed(DefaultEpoch+5)),
		WithSequenceStart(func() int { return MaxSequence }))
	first, _ := g.NextID()
	borrowed, _ := g.NextID()
	if first&MaxSequence != MaxSequence || borrowed>>22 != 6 || borrowed&MaxSequence != 0 {
		t.Fatalf("first=%d borrowed=%d", first, borrowed)
	}
}

func TestSequenceStartUsesLow12Bits(t *testing.T) {
	for in, want := range map[int]int{4096*3 + 42: 42, -1: 4095, -4096: 0, -4095: 1, 1 << 30: 0} {
		g := mustNew(t, WithNode(1), WithClock(fixed(DefaultEpoch+5)),
			WithSequenceStart(func() int { return in }))
		v, err := g.NextID()
		if err != nil || int(v)&MaxSequence != want || v>>22 != 5 || int(v>>12)&MaxNode != 1 {
			t.Errorf("start %d: v=%d seq=%d err=%v, want seq %d", in, v, int(v)&MaxSequence, err, want)
		}
	}
}

func TestNilSequenceStartUsesDefault(t *testing.T) {
	g := mustNew(t, WithNode(1), WithClock(stepping()), WithSequenceStart(nil))
	seen := map[int64]bool{}
	for i := 0; i < 100; i++ {
		v, _ := g.NextID()
		seen[v&MaxSequence] = true
	}
	if len(seen) < 50 {
		t.Fatalf("only %d distinct starts", len(seen))
	}
}

func TestGeneratorsSharingANodeRarelyCollide(t *testing.T) {
	a := mustNew(t, WithNode(5), WithClock(stepping()))
	b := mustNew(t, WithNode(5), WithClock(stepping()))
	same := 0
	for i := 0; i < 4096*5; i++ {
		x, _ := a.NextID()
		y, _ := b.NextID()
		if x == y {
			same++
		}
	}
	// About 5 are expected; without random starts all 20,480 would collide.
	if same >= 30 {
		t.Fatalf("%d collisions", same)
	}
}

func TestGeneratorsWithOneNodeNeverRepeatEachOther(t *testing.T) {
	pair := []*Generator{mustNew(t, WithNode(7)), mustNew(t, WithNode(7))}
	last := int64(-1)
	for i := 0; i < 40000; i++ {
		id, err := pair[i%2].NextID()
		if err != nil || id <= last {
			t.Fatalf("ID %d: %d after %d (%v)", i, id, last, err)
		}
		last = id
	}
	// A generator with its own clock or start keeps to itself, so tests stay predictable.
	for i := 0; i < 2; i++ {
		g := mustNew(t, WithNode(7), WithClock(func() int64 { return DefaultEpoch }), WithSequenceStart(func() int { return 0 }))
		if id, _ := g.NextID(); id != 7<<12 {
			t.Fatalf("got %d", id)
		}
	}
}

func TestGoroutinesWithTheirOwnGeneratorsNeverShareAnID(t *testing.T) {
	var seen sync.Map
	var wg sync.WaitGroup
	for i := 0; i < 8; i++ {
		g := mustNew(t, WithNode(8))
		wg.Add(1)
		go func() {
			defer wg.Done()
			for j := 0; j < 5000; j++ {
				id, _ := g.NextID()
				if _, repeated := seen.LoadOrStore(id, true); repeated {
					t.Errorf("%d repeated", id)
					return
				}
			}
		}()
	}
	wg.Wait()
}

type constantReader byte

func (c constantReader) Read(p []byte) (int, error) {
	for i := range p {
		p[i] = byte(c)
	}
	return len(p), nil
}

func TestEveryMillisecondReadsFreshRandomBytes(t *testing.T) {
	// State kept in memory would be repeated by every process restored from one snapshot.
	g := mustNew(t, WithNode(1), WithClock(stepping()))
	if _, err := g.NextID(); err != nil {
		t.Fatal(err)
	}
	saved := rand.Reader
	defer func() { rand.Reader = saved }()
	rand.Reader = constantReader(0xAA)
	for i := 0; i < 3; i++ {
		if id, err := g.NextID(); err != nil || id&MaxSequence != 0xAAA {
			t.Fatalf("got %#x, %v", id&MaxSequence, err)
		}
	}
}

func TestEachGeneratorHasItsOwnRandomStream(t *testing.T) {
	a := mustNew(t, WithNode(1), WithClock(stepping()))
	b := mustNew(t, WithNode(1), WithClock(stepping()))
	differ := false
	for i := 0; i < 50; i++ {
		x, _ := a.NextID()
		y, _ := b.NextID()
		differ = differ || x != y
	}
	if !differ {
		t.Fatal("two generators produced identical streams")
	}
}

func TestClockGoingBackwardsStaysMonotonic(t *testing.T) {
	now := DefaultEpoch + 100
	g := mustNew(t, WithNode(2), WithClock(func() int64 { return now }))
	a, _ := g.NextID()
	now -= 50
	b, _ := g.NextID()
	if b <= a {
		t.Fatalf("%d <= %d", b, a)
	}
}

func TestStrictlyMonotonicAndSortableStrings(t *testing.T) {
	g := mustNew(t, WithNode(3))
	ids := make([]string, 20000)
	seen := make(map[string]struct{}, len(ids))
	for i := range ids {
		id, err := g.Generate("evt")
		if err != nil {
			t.Fatal(err)
		}
		ids[i] = id
		seen[id] = struct{}{}
	}
	if len(seen) != len(ids) || !sort.StringsAreSorted(ids) {
		t.Fatal("IDs not unique and sorted")
	}
}

func TestConcurrency(t *testing.T) {
	g := mustNew(t, WithNode(9))
	const workers, per = 8, 5000
	var (
		mu  sync.Mutex
		wg  sync.WaitGroup
		all = make(map[int64]struct{}, workers*per)
	)
	for w := 0; w < workers; w++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			local := make([]int64, 0, per)
			for i := 0; i < per; i++ {
				v, err := g.NextID()
				if err != nil {
					t.Error(err)
					return
				}
				local = append(local, v)
			}
			mu.Lock()
			for _, v := range local {
				all[v] = struct{}{}
			}
			mu.Unlock()
		}()
	}
	wg.Wait()
	if len(all) != workers*per {
		t.Fatalf("got %d unique IDs, want %d", len(all), workers*per)
	}
}

func TestConcurrentPackageLevel(t *testing.T) {
	var wg sync.WaitGroup
	for w := 0; w < 4; w++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for i := 0; i < 1000; i++ {
				if _, err := Generate("c"); err != nil {
					t.Error(err)
					return
				}
			}
		}()
	}
	wg.Wait()
}

func TestCustomEpoch(t *testing.T) {
	epoch := int64(1_600_000_000_000)
	g := mustNew(t, WithNode(0), WithEpoch(epoch), WithClock(fixed(epoch+42)))
	id, _ := g.Generate("u")
	p, _ := g.Parse(id)
	if p.Timestamp != epoch+42 || g.Epoch() != epoch {
		t.Fatalf("custom epoch timestamp %d", p.Timestamp)
	}
	p, _ = Parse(id)
	if p.Timestamp != DefaultEpoch+42 {
		t.Fatalf("default epoch timestamp %d", p.Timestamp)
	}
	g0 := mustNew(t, WithNode(0), WithEpoch(0), WithClock(fixed(5)))
	if v, err := g0.NextID(); err != nil || v>>22 != 5 {
		t.Fatalf("epoch 0: %d, %v", v, err)
	}
}

func TestClockBeforeEpoch(t *testing.T) {
	g := mustNew(t, WithNode(0), WithClock(fixed(DefaultEpoch-1)))
	if _, err := g.NextID(); !errors.Is(err, ErrClockBeforeEpoch) {
		t.Fatalf("err = %v", err)
	}
	if _, err := g.Generate("u"); !errors.Is(err, ErrClockBeforeEpoch) {
		t.Fatalf("Generate err = %v", err)
	}
	if _, err := g.Secret("u"); !errors.Is(err, ErrClockBeforeEpoch) {
		t.Fatalf("Secret err = %v", err)
	}
}

func TestTimestampExhaustion(t *testing.T) {
	g := mustNew(t, WithNode(0), WithClock(fixed(DefaultEpoch+1<<41)))
	if _, err := g.NextID(); !errors.Is(err, ErrExhausted) {
		t.Fatalf("err = %v", err)
	}
	ok := mustNew(t, WithNode(0), WithClock(fixed(DefaultEpoch+1<<41-1)), WithSequenceStart(zero))
	v, err := ok.NextID()
	if err != nil || v>>22 != MaxTimestamp {
		t.Fatalf("v = %d, %v", v, err)
	}
	// Borrowing past the final millisecond must also fail, not wrap.
	for i := 0; i < MaxSequence; i++ {
		if _, err := ok.NextID(); err != nil {
			t.Fatal(err)
		}
	}
	if _, err := ok.NextID(); !errors.Is(err, ErrExhausted) {
		t.Fatalf("overflow err = %v", err)
	}
}

func TestBadNode(t *testing.T) {
	for _, n := range []int{-1, 1024, 1 << 30} {
		if _, err := New(WithNode(n)); !errors.Is(err, ErrInvalidNode) {
			t.Errorf("WithNode(%d): %v", n, err)
		}
	}
	for _, n := range []int{0, 1023} {
		if g, err := New(WithNode(n)); err != nil || g.Node() != n {
			t.Errorf("WithNode(%d): %v", n, err)
		}
	}
}

func TestBadEpoch(t *testing.T) {
	const max = MaxValue - MaxTimestamp // epoch + timestamp must fit an int64
	for _, epoch := range []int64{-1, max + 1, MaxValue} {
		if _, err := New(WithNode(0), WithEpoch(epoch)); !errors.Is(err, ErrInvalidEpoch) {
			t.Fatalf("epoch %d: err = %v", epoch, err)
		}
	}
	p, err := mustNew(t, WithNode(0), WithEpoch(max)).Parse("a_AzL8n0Y58m7")
	if err != nil || p.Timestamp != MaxValue {
		t.Fatalf("largest epoch: %d, %v", p.Timestamp, err)
	}
}

func TestNilClockUsesSystemClock(t *testing.T) {
	g := mustNew(t, WithNode(0), WithClock(nil))
	v, err := g.NextID()
	if err != nil {
		t.Fatal(err)
	}
	p, _ := Encode("x", v)
	parsed, _ := Parse(p)
	if d := time.Since(parsed.Time()); d < -time.Second || d > time.Second {
		t.Fatalf("timestamp off by %v", d)
	}
}

func TestNodeFromEnv(t *testing.T) {
	t.Setenv(NodeEnv, "321")
	if g := mustNew(t); g.Node() != 321 {
		t.Fatalf("node = %d", g.Node())
	}
	if g := mustNew(t, WithNode(4)); g.Node() != 4 {
		t.Fatalf("explicit node = %d", g.Node())
	}
	t.Setenv(NodeEnv, "0007")
	if g := mustNew(t); g.Node() != 7 {
		t.Fatalf("node = %d", g.Node())
	}
}

func TestBadNodeEnv(t *testing.T) {
	for _, raw := range []string{"1024", "-1", "abc", "1.5", "\u00b2", " 1", "1 ", "+1", "00001"} {
		t.Setenv(NodeEnv, raw)
		if _, err := New(); !errors.Is(err, ErrInvalidNode) {
			t.Errorf("%s=%q: err = %v", NodeEnv, raw, err)
		}
		// An explicit node still wins over a broken environment.
		if _, err := New(WithNode(1)); err != nil {
			t.Errorf("explicit node with %q: %v", raw, err)
		}
	}
}

func TestDefaultGeneratorPropagatesEnvError(t *testing.T) {
	reset := func() { defaultGen.Store(nil) }
	reset()
	t.Cleanup(reset)
	t.Setenv(NodeEnv, "9999")
	if _, err := Generate("u"); !errors.Is(err, ErrInvalidNode) {
		t.Fatalf("Generate err = %v", err)
	}
	if _, err := Secret("u"); !errors.Is(err, ErrInvalidNode) {
		t.Fatalf("Secret err = %v", err)
	}
	if _, err := NextID(); !errors.Is(err, ErrInvalidNode) {
		t.Fatalf("NextID err = %v", err)
	}
	// Parsing does not need a generator.
	if !IsValid("user_00000000000") {
		t.Fatal("IsValid failed")
	}

	reset()
	t.Setenv(NodeEnv, "12")
	v, err := NextID()
	if err != nil {
		t.Fatal(err)
	}
	if node := int(v>>SequenceBits) & MaxNode; node != 12 {
		t.Fatalf("default node = %d", node)
	}
}

func TestDefaultGeneratorRecoversFromBadEnv(t *testing.T) {
	saved := defaultGen.Swap(nil)
	defer defaultGen.Store(saved)
	t.Setenv(NodeEnv, "abc")
	if _, err := Generate("user"); !errors.Is(err, ErrInvalidNode) {
		t.Fatalf("err = %v", err)
	}
	t.Setenv(NodeEnv, "7")
	id, err := Generate("user")
	if err != nil {
		t.Fatal(err)
	}
	if p, _ := Parse(id); p.Node != 7 {
		t.Fatalf("node = %d, want 7", p.Node)
	}
}

func TestExtremeClockStaysExhausted(t *testing.T) {
	g := mustNew(t, WithNode(0), WithEpoch(0), WithClock(fixed(MaxValue)))
	for i := 0; i < 5000; i++ {
		if id, err := g.NextID(); !errors.Is(err, ErrExhausted) {
			t.Fatalf("call %d = %d, %v", i, id, err)
		}
	}
}

func TestRandomNodeInRange(t *testing.T) {
	t.Setenv(NodeEnv, "")
	seen := map[int]bool{}
	for i := 0; i < 200; i++ {
		g := mustNew(t)
		if g.Node() < 0 || g.Node() > MaxNode {
			t.Fatalf("node %d", g.Node())
		}
		seen[g.Node()] = true
	}
	if len(seen) < 100 {
		t.Fatalf("only %d distinct random nodes in 200 tries", len(seen))
	}
}

func TestEncodeRejectsBadValues(t *testing.T) {
	for _, v := range []int64{-1, -1 << 63} {
		if _, err := Encode("x", v); !errors.Is(err, ErrInvalidValue) {
			t.Errorf("Encode(%d): %v", v, err)
		}
	}
}

func TestParseErrorKinds(t *testing.T) {
	_, err := Parse("Bad_00000000000")
	if !errors.Is(err, ErrInvalidID) || !errors.Is(err, ErrInvalidPrefix) {
		t.Fatalf("bad prefix err = %v", err)
	}
	if _, err := Parse("user_AzL8n0Y58m8"); !errors.Is(err, ErrInvalidID) || errors.Is(err, ErrInvalidPrefix) {
		t.Fatalf("overflow err = %v", err)
	}
}

func TestNextIDFitsSignedBigint(t *testing.T) {
	v, err := NextID()
	if err != nil || v <= 0 {
		t.Fatalf("v = %d, %v", v, err)
	}
}

func TestValidPrefixMatchesSpecGrammar(t *testing.T) {
	cases := map[string]bool{
		"a": true, "a1": true, "api_key": true, "a_1": true, "a_b_c": true,
		"a__b": false, "a_": false, "_a": false, "1a": false, "A": false, "": false,
		strings.Repeat("a", 32): true, strings.Repeat("a", 33): false,
	}
	for s, want := range cases {
		if got := validPrefix(s); got != want {
			t.Errorf("validPrefix(%q) = %v", s, got)
		}
	}
}

// --------------------------------------------------------------------------
// Allocations, benchmarks and fuzzing
// --------------------------------------------------------------------------

func TestAllocations(t *testing.T) {
	g := mustNew(t, WithNode(1))
	if n := testing.AllocsPerRun(1000, func() { _, _ = g.Generate("user") }); n > 1 {
		t.Errorf("Generate allocs = %v, want <= 1", n)
	}
	if n := testing.AllocsPerRun(1000, func() { _, _ = g.Secret("user") }); n > 1 {
		t.Errorf("Secret allocs = %v, want <= 1", n)
	}
	if n := testing.AllocsPerRun(1000, func() { _, _ = Parse("user_0JEZkG9znAe") }); n > 0 {
		t.Errorf("Parse allocs = %v, want 0", n)
	}
	if n := testing.AllocsPerRun(1000, func() { _, _ = g.NextID() }); n > 0 {
		t.Errorf("NextID allocs = %v, want 0", n)
	}
}

func BenchmarkNextID(b *testing.B) {
	g := mustNew(b, WithNode(1))
	b.ReportAllocs()
	for i := 0; i < b.N; i++ {
		_, _ = g.NextID()
	}
}

func BenchmarkGenerate(b *testing.B) {
	g := mustNew(b, WithNode(1))
	b.ReportAllocs()
	for i := 0; i < b.N; i++ {
		_, _ = g.Generate("user")
	}
}

func BenchmarkGenerateParallel(b *testing.B) {
	g := mustNew(b, WithNode(1))
	b.ReportAllocs()
	b.RunParallel(func(pb *testing.PB) {
		for pb.Next() {
			_, _ = g.Generate("user")
		}
	})
}

func BenchmarkSecret(b *testing.B) {
	g := mustNew(b, WithNode(1))
	b.ReportAllocs()
	for i := 0; i < b.N; i++ {
		_, _ = g.Secret("api_key")
	}
}

func BenchmarkParse(b *testing.B) {
	b.ReportAllocs()
	for i := 0; i < b.N; i++ {
		_, _ = Parse("user_0JEZkG9znAe")
	}
}

func BenchmarkEncode(b *testing.B) {
	b.ReportAllocs()
	for i := 0; i < b.N; i++ {
		_, _ = Encode("user", 132271570944028714)
	}
}

func FuzzParse(f *testing.F) {
	v := loadVectors(f)
	for _, x := range v.Valid {
		f.Add(x.ID)
	}
	for _, x := range v.Invalid {
		f.Add(x)
	}
	f.Fuzz(func(t *testing.T, id string) {
		p, err := Parse(id)
		if err != nil {
			if !errors.Is(err, ErrInvalidID) {
				t.Fatalf("error %v does not wrap ErrInvalidID", err)
			}
			if IsValid(id) {
				t.Fatal("IsValid true for unparseable ID")
			}
			return
		}
		if !IsValid(id, p.Prefix) || p.Value < 0 {
			t.Fatalf("inconsistent parse %+v", p)
		}
		s, err := Encode(p.Prefix, p.Value)
		if err != nil {
			t.Fatalf("Encode: %v", err)
		}
		want := id
		if p.Secret {
			want = id[:len(id)-SecretLength]
		}
		if s != want {
			t.Fatalf("Encode(Parse(%q)) = %q", id, s)
		}
		rebuilt := (p.Timestamp-DefaultEpoch)<<22 | int64(p.Node)<<12 | int64(p.Sequence)
		if rebuilt != p.Value {
			t.Fatalf("fields %+v do not rebuild value", p)
		}
	})
}
