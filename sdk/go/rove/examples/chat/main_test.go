package main

import (
	"testing"

	"github.com/GrayCodeAI/rove/sdk/go/rove"
)

func TestDraftEditsCodePoints(t *testing.T) {
	c := new(chat)
	c.insert("A😀界e\u0301")
	c.key(rove.Key{Name: "home"})
	c.key(rove.Key{Name: "right"})
	c.key(rove.Key{Name: "delete"})
	if string(c.draft) != "A界e\u0301" {
		t.Fatal(string(c.draft))
	}
	c.key(rove.Key{Name: "right"})
	c.key(rove.Key{Name: "backspace"})
	c.insert("🙂")
	if string(c.draft) != "A🙂e\u0301" || c.cursor != 2 {
		t.Fatal(string(c.draft), c.cursor)
	}
}
