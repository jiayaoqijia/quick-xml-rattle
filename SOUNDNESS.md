# Proof boundary

The six libraries under this repository contain total Rattle functions with AnTT contracts. The [Rattle threat model](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md) describes the compiler, standard library, checker, assumptions and target. Claims apply to the specified Linux x86-64 build under those assumptions. A successful proof build does not establish a deployment resource bound.

The scanner specification is a recurrence over bytes, a mode and quote or delimiter state. Its loop maintains the same eventual result on the remaining suffix and preserves the original length as consumed plus remaining. Event framing cuts a payload and records how much to consume. The reader checks exact name bytes before popping an open tag. When it refuses an event both the stack and the remaining input stay unchanged.

The chunk interface treats the current byte slice and the caller's final-input flag as inputs. A NEED_MORE result always consumes zero bytes and preserves the stack. The API cannot enforce correct buffering by the caller. Full partition invariance is tested on selected fixtures.

Namespace resolution models a fold over open start tags followed by the current tag, taking the nearest matching declaration. It returns raw bytes. Well-formed namespace declarations and valid attribute syntax are assumptions of the intended XML interpretation. The byte-level contracts still define behavior outside that profile.

The writer proves exact emitted bytes for each raw payload. There is no general read-after-write theorem for arbitrary bytes. Neither the upstream Rust implementation nor the oracle is a logical premise of the proofs. The differential and split tests provide empirical checks against specification mistakes.
