A bead here waits for a person: {{operator}} decides. No agent works this
stage. The bead carries the question and the options, written by whoever sent
it here; if it does not, ask them before deciding.

A bead leaves once the answer is on it, as a note. The stage has no outcomes;
the person answering moves it (`yardr review`, or
`yardr bead advance <id> --to <stage>`):

- to `new`, when a builder can now finish it;
- to `out`, when the branch is to be handed to the person again;
- to `hand`, when the person is to be asked again whether their commits are
  pushed;
- to `back`, when what the person pushed is to be fetched again;
- to `review`, when the branch is ready to be reviewed as it stands;
- to `backlog`, when the answer changes what the bead is and the yardmaster must
  reshape it.

A decision that is not about one piece of work can be a bead created straight
into `decide`, closed with the answer as its reason
(`yardr bead close <id> --reason "..."`).

## Ask
kind: moves
question: Where should this bead go next?
context:
- The bead waits for a person; what it needs is in its notes.
- Pick where it goes. Your words with the pick stay on the bead for whoever works it next.
