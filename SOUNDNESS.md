# Proof boundary

The seven libraries contain total Rattle functions with AnTT contracts. The [Rattle threat model](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md) describes the compiler, standard library, checker, assumptions and target. Claims apply to the specified Linux x86-64 build under those assumptions.

The scanner specification is a recurrence over bytes, a mode and quote or delimiter state. Its loop maintains the original scan result and preserves the original length as consumed plus remaining. Its invariant also tracks arbitrary continuations of the input. If the scan stopped before the end, appending any suffix preserves that position. Event framing cuts a payload and records how much to consume.

The raw reader checks exact name bytes before popping an open tag. When it refuses an event both the stack and the remaining input stay unchanged. The chunk reader models the input window and final flag. Its final projection, including any error, equals the raw slice specification for that window and starting stack. For either streaming API an emitted event other than NEED_MORE has the same payload, consumption and stack transition as the slice specification on the current window. Every event other than NEED_MORE and EOF consumes a positive number of bytes. The scanner theorem alone does not establish whole-parser invariance for arbitrary partitions. That property is tested on selected schedules.

The namespace-aware reader scans attributes, tests for duplicate lexical keys and checks reserved declarations. Its model keeps a stack of open tags and a parallel stack of remaining declaration quotas. END resolves its name before the pop. Each successful transition charges the consumed byte count or, for NEED_MORE, the full window. Quota stack length stays aligned with nesting and the configured depth bound is preserved from an initial empty state. Failure is atomic. The diagnostic code agrees with the specified success or failure of the same step. The reader cannot enforce correct buffering by the caller or stop repeated external retries.

Namespace resolution folds over open tags followed by a current start or empty tag. URI bytes remain escaped. This model assumes a valid XML interpretation of the input and defines byte-level behavior outside that profile. It does not prove all XML name, character or namespace rules. See [SECURITY.md](SECURITY.md).

The writer proves exact raw event delimiters, escape substitutions, atomic bounded appends, the resulting logical lengths and draining. Bounds apply to returned or accumulated bytes. They do not describe allocator capacity, temporary memory, physical I/O or total resource use. There is no general read-after-write theorem for arbitrary bytes.

Neither the upstream Rust implementation nor the oracle is a logical premise of the proofs. Differential and split tests provide empirical checks against specification mistakes.
