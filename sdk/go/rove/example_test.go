package rove_test

import (
	"context"
	"errors"
	"fmt"

	"github.com/GrayCodeAI/rove/sdk/go/rove"
	"github.com/GrayCodeAI/rove/sdk/go/rove/el"
	"github.com/GrayCodeAI/rove/sdk/go/rove/ui"
)

// Print shows a view in Rove, or its plain text elsewhere (here: a test's
// stdout is not a terminal).
func ExamplePrint() {
	view := rove.Main(ui.Card{
		Head:     ui.T("Deploy"),
		Status:   ui.Done,
		Children: ui.Nodes(ui.KV{Items: []ui.Pair{{K: ui.T("service"), V: ui.T("api")}, {K: ui.T("region"), V: ui.T("eu-west-1")}}}),
	})
	if err := rove.Print(context.Background(), view, rove.PrintOptions{}); err != nil {
		fmt.Println(err)
	}
	// Output:
	// Deploy (done)
	//   service  api
	//   region   eu-west-1
}

// Ask returns ErrUnsupported without TSP, so the program asks its own way.
func ExampleAsk() {
	form := el.Form{Common: ui.Common{Key: "ask"}, Children: ui.Nodes(
		ui.Card{Head: ui.T("Which size?"), Common: ui.Common{Key: "q", Max: &ui.Bounds{W: ui.Ch(48)}}, Children: ui.Nodes(
			ui.Row{Gap: ui.GapLG, Common: ui.Common{Key: "sizes"}, Children: ui.Nodes(
				el.Label{Children: ui.Nodes(el.Input{Type: el.Radio, Name: "size", Value: "s"}, el.Span{Text: "Small"})},
			)},
			ui.Button{Text: "Create", Variant: ui.ButtonPrimary,
				Common: ui.Common{Key: "go", Actions: &ui.Actions{Click: "submit"}}},
		)},
	)}
	answer, err := rove.Ask(context.Background(), rove.Main(form), rove.AskOptions{Font: rove.FontSans})
	switch {
	case errors.Is(err, rove.ErrUnsupported):
		fmt.Println("no TSP: ask on stdin")
	case answer != nil:
		fmt.Println("size:", answer.Values.String("size"))
	}
	// Output: no TSP: ask on stdin
}

// A session renders views into frames and reads keys and events.
func ExampleConnect() {
	ctx := context.Background()
	s, err := rove.Connect(ctx, rove.Options{App: "demo"})
	if err != nil {
		fmt.Println(err)
		return
	}
	defer s.Close()
	sf, _ := s.Open(rove.SurfaceOptions{Mode: rove.Flow})
	count := 0
	render := func() { _ = sf.Render(rove.Main(ui.Text{Text: fmt.Sprint("clicked ", count)})) }
	render()
	_ = s.Run(ctx, func(in rove.Input) error {
		if k, ok := in.(rove.Key); ok && k.Is("escape") {
			return rove.ErrStop
		}
		count++
		render()
		return nil
	})
	// Output: rove: TSP is not available
}

// A reconciler diffs views into frame ops with ids derived from keys.
func ExampleReconciler() {
	r := rove.NewReconciler("s1")
	_, _ = r.Diff(rove.Main(ui.Md{Text: "Checking", Common: ui.Common{Key: "m"}}))
	ops, _ := r.Diff(rove.Main(ui.Md{Text: "Checking the build", Common: ui.Common{Key: "m"}}, ui.Rule{}))
	b, _ := rove.Marshal(ops)
	fmt.Println(string(b))
	// Output: [["add","main.1","main",null,{"id":"main.1","k":"rule"}],["text","main.m","append"," the build"]]
}

// Handlers attach to nodes; the click action is named for them.
func ExampleHandlers() {
	r := rove.NewReconciler("s1")
	button := el.Button{Text: "Go", Common: ui.Common{Key: "go", OnClick: func(a *rove.Action) {}}}
	ops, _ := r.Diff(rove.Main(button))
	b, _ := rove.Marshal(ops)
	fmt.Println(string(b))
	// Output: [["add","main","s1",null,{"id":"main","k":"col","c":[{"id":"main.go","k":"el","p":{"actions":{"click":"click"},"key":"go","tag":"button","text":"Go"}}]}]]
}

// The input parser splits TSP events out of keys; the key decoder names keys.
func ExampleParser() {
	var p rove.Parser
	var d rove.KeyDecoder
	for _, it := range p.Feed([]byte("a\x1b_tsp;e;{\"ev\":\"ack\",\"sf\":\"s1\",\"s\":3}\x1b\\\x1b[1;5C")) {
		switch {
		case it.Keys != nil:
			for _, k := range d.Feed(it.Keys) {
				fmt.Println("key", k)
			}
		case it.Event != nil:
			if ack, ok := it.Event.(*rove.Ack); ok {
				fmt.Println("ack", ack.S)
			}
		}
	}
	// Output:
	// key a
	// ack 3
	// key ctrl+right
}

// Plain renders a view as text for output outside Rove.
func ExamplePlain() {
	fmt.Print(rove.Plain(rove.Main(
		ui.Progress{Value: new(0.25), Label: ui.T("uploading")},
		ui.List{Children: ui.Nodes(ui.Item{Label: ui.T("api")}, ui.Item{Label: ui.T("web")})},
	), 0))
	// Output:
	// [#####---------------] 25% uploading
	// - api
	// - web
}
