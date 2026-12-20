package entity_test

import (
	"fmt"

	entity "github.com/deliberatelygeneric/entity/go"
)

func Example() {
	id, err := entity.Generate("user")
	if err != nil {
		panic(err)
	}
	fmt.Println(entity.IsValid(id, "user"))
	// Output: true
}

func ExampleNew() {
	ms := entity.DefaultEpoch + 1000
	g, err := entity.New(
		entity.WithNode(7),
		entity.WithClock(func() int64 { return ms }),
		entity.WithSequenceStart(func() int { return 0 }), // predictable output
	)
	if err != nil {
		panic(err)
	}
	id, _ := g.Generate("order")
	p, _ := g.Parse(id)
	fmt.Println(id, p.Node, p.Sequence, p.Time().Format("2006-01-02T15:04:05.000Z"))
	// Output: order_000004ZqzWy 7 0 2025-01-01T00:00:01.000Z
}

func ExampleParse() {
	p, err := entity.Parse("org_09lnvBHUweI")
	if err != nil {
		panic(err)
	}
	fmt.Println(p.Prefix, p.Value, p.Node, p.Sequence, p.Time().Format("2006-01-02"))
	// Output: org 132271570944028714 7 42 2026-01-01
}

func ExampleEncode() {
	id, _ := entity.Encode("user", 4194304)
	fmt.Println(id)
	// Output: user_0000000Hb84
}

func ExampleGenerator_Secret() {
	g, _ := entity.New(entity.WithNode(1))
	key, _ := g.Secret("api_key")
	p, _ := g.Parse(key)
	fmt.Println(len(key), p.Prefix, p.Secret)
	// Output: 41 api_key true
}
