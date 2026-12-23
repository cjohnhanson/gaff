<!-- metadata
title: "How gaff works"
description: "How events, counters, and host capabilities determine context delivery and refusals"
type: explanation
-->

# How gaff works

gaff responds to events from a host, the program running a coding agent.
It adds context at selected events and can refuse tool calls or stops.
Each invocation reads one event, updates session state, and exits.
An adapter translates the host's events and formats gaff's response.

## Counting and cadence

Instructions given at the beginning of a long session compete with later conversation and tool output.
gaff repeats selected text after counted activity rather than after elapsed time.

A section contains a file's text. It becomes pending at session start and can have a refresh cadence.
A reminder contains text in the configuration and needs a cadence.
A cadence is an interval measured in tool calls or user prompts.

gaff marks due text as pending until an event can carry session context: a flush point.

The tool-call counter needs a per-call id after the adapter translates the event.
Repeating the id counts the call once, including when success and failure events name the same call.
Prompt events increment a separate counter.
A prompt can cross its cadence and deliver the resulting text during that same event.

## Delivery depends on the host

A host decides which events it sends and how it consumes hook output.
Claude Code receives due text after a batch of tool calls; Codex waits for the next prompt.
Several cadence crossings before that event produce one delivery.
The [host capability table](configuration.md#host-adapters-and-the-event-vocabulary) lists other context channels.

A one-shot reminder is text scheduled for a later tool-call count in one session.
A handler runs a command, either to add context or to refuse a stop.

A flush combines text within a configured byte budget.
User sections and reminders come first, followed by one-shot reminders and handlers, which also belong to the user group.
Repository sections and reminders follow that group.

gaff keeps sections and reminders whole. A partial instruction could lose the condition that gives it meaning.
A section, reminder, or one-shot reminder that fits alone can wait when earlier text consumes the available space.
A section or reminder larger than the budget does not arrive.

A context handler runs at session start regardless of its cadence.
Later attempts follow the cadence, even when a command fails or its output does not fit.
gaff can shorten handler output to fit the remaining space, or omit it if the shortened output still cannot fit.
Blocking handlers use standard output as the refusal message and run again at later stop attempts, without a cadence.

## Sessions and compaction

gaff keeps counters and pending entries separately for each session in each working directory.
Starting with the same session id continues its counters; a new id starts at zero.

Compaction replaces conversation history with a shorter representation.
Earlier instructions need not survive in their original form.
Compaction makes sections and delivered one-shot reminders pending for the next flush, without another count.
The counters continue from their stored values.

A profile, a named configuration, can also change the text a session needs.
Switching profiles makes the selected sections pending at the next flush.

The injection log records context prepared for output.
It cannot establish host receipt or agent compliance.

## Text, commands, and trust

A repository can supply project text without choosing a command to run during an agent event.
Handlers live in a separate user file and require trust for the current directory.
Git checks and generated workflows have their own command declarations and setup paths.
Hook agents declare commands in the user file and require directory trust.
They run through the named dispatch command, not on host events.

Guards belong to the user file; project configuration cannot replace them.
Repository profiles cannot disable user sections or reminders, but same-name entries replace the user's text without a warning.

An absolute handler executable prevents the repository from choosing that first program through its search path.
The program can still read project configuration, such as `.git/config`, which can select other commands.
This is why directory trust applies to the command's working directory, including subdirectories as separate locations.

The child environment excludes unlisted variables and repository paths from its executable search path.
These controls limit accidental inheritance.
They do not isolate an agent that can edit the user's files or grant trust itself.

A guard matches the text of a proposed tool call.
It can steer a cooperative agent away from a command form without understanding equivalent shell expressions.
An allowance lets one matching call pass in one session for a guard declared outside a profile.
Neither pattern matching nor the allowance record forms a security boundary.

## Refusals and failures

A refusal means that a declared condition rejects an action.
A hook fault means that gaff could not perform its work.
The host treats these outcomes differently so a broken reminder does not end a session.
A malformed user file disables its guards.
An invalid pattern disables that guard; other guards still run.
The hook reports the error on calls to matching tools, or on every tool call if the tool-name pattern is broken.
Configuration checking reports the error too.
A malformed repository file leaves user guards active.

A guard refuses a tool call.
A hold refuses a stop with text until cleared or until its configured refusal count expires.
A blocking handler refuses a stop when a quick command returns failure.
These stop refusals require a host with a stop hook.
The host asks at the end of each turn; a refusal continues that turn without returning a prompt to the user.
A slow stop check would delay the host while it waits for permission to end the turn.
gaff limits that wait and allows stopping if the check times out.
Repeated refusals have an escape from an endless stop loop.
The [stop reference](configuration.md#refusing-a-stop) gives the limits.
Neither a hold nor a timed-out check proves that work finishes.

Hook-agent dispatch requires a completed verdict; faults and refusals exit 2.

Git hooks have a different purpose: a failed check must stop a commit or push.
They return failure even when configuration is broken.
The [exit-status table](cli-reference.md#exit-status) separates these command contracts.

## Checks beyond one workstation

Local Git hooks depend on installation and can be bypassed.
CI repeats the repository's checks where a local bypass does not remove them.

A sign-off is a review verdict recorded in a Git note on a commit.
gaff checks the required verdicts against the pushed tips.
It cannot identify the writer of a note or establish that an independent review occurred.
The [review guide](how-to-reviews.md) separates the review, its record, and the check that consumes it.
