summary: A hand bead waits here until it names the view and what the person wants to polish.

A hand bead waits here, where `yardr bead create -t hand` puts it, until it is
shaped. No agent works this stage.

A hand bead names the view and what the person wants to polish in it. Shaping
is checking that it does. A bead the person shelved from `hand` waits here too,
and when it is moved to `out` again, `scripts/hand-out` moves a branch nobody
committed on up to the base as it is then.

The stage has no outcomes; whoever shapes the bead moves it:

- to `out`, once it names both (`yardr bead advance <id> --to out`), where the
  branch is pushed for the person;
- to `decide`, when what the bead should be is {{operator}}'s to decide: the
  question and the options go into the bead first
  (`yardr bead advance <id> --to decide`).
