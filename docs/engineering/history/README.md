# STM32U5 development history reconstruction

## Purpose

On December 7, 2026, the consolidated STM32U5 cryptographic
primitive development was integrated into main through pull
request #10.

One historical unsigned merge commit prevented integration under
the repository's verified-signature requirement. Rather than
weaken repository protections or squash the development history,
the affected commit objects were reconstructed and signed.

The original history remains preserved through signed archival
tags.

## Commit identities

| Object | Git object identifier |
| --- | --- |
| Common base | `4de3f13e4031d4b551e27a90fa50c4885cdc9c15` |
| Original unsigned merge | `acd30b04b9308b0d049917cbdc4256c97a7ca508` |
| Signed replacement merge | `b3159585f7d04604ac8e9955bff7bbc99899499c` |
| Original integration tip | `0b9edbefbb925905f1126bb087ccde1e6e6349dd` |
| Reconstructed integration tip | `82a88c890318186deed1d88af92f99ef1c8731f4` |
| Final main merge commit | `43a52774d8f3ae2b025964b475507a03c13e5128` |
| Common integration tree | `58b5aabb5e3619822754fae3b142bba893f2669c` |

The signed tag `archive/stm32u5-consolidation-verified` anchors
the complete original integration history.

## Reconstruction method

The reconstruction processed the original commits in
topological order.

The affected set consisted of the unsigned merge commit and
all its descendants within the integration history.

Unaffected commits retained their original object identities.
Affected commits were reconstructed using `git commit-tree -S`,
with their original tree objects and mapped parent identities.

No patches were replayed, no merge conflicts were resolved
again, and no source files were modified.

Of the 57 development commits:

- 38 retained their original commit identities.
- 19 were reconstructed and signed.
- All 57 corresponding historical source trees were preserved.

## Verified invariants

The reconstruction utility checked:

- Equality of corresponding tree object identifiers.
- Equality of original author metadata.
- Equality of raw commit messages.
- Preservation of ordered parent relationships.
- Bijectivity of the original-to-replacement commit mapping.
- Equality of the final integration trees.
- Equality of the reconstructed and mapped commit sets.
- Cryptographic validity of each replacement commit signature.

The mapping was subsequently examined for structural consistency.

The reconstructed history was integrated through the ordinary
protected pull-request process, using a conventional merge
commit. Repository protections were not bypassed.

## Signature provenance

The replacement commits were signed using the maintainer's
configured SSH signing key:

    ECDSA SHA256:s+HyITbjldN9OYI0AV0Hrutggm09hDb0yymYV8lhDbQ

The reconstruction retained original author metadata but used
the current committer identity and committer timestamps.

The replacement signatures attest to the reconstructed objects.
They are not representations of signatures made at the time
the original commits were created.

## Physical verification provenance

The physical accelerator correctness record intentionally
references the original tested revision:

    00e62c1c9e6fac3cd4f0a3bff7a4d334e56dd26a

Its reconstructed counterpart is:

    8228e6c31c98b0ac7ada797655a22542d1fb77fa

Their common tree is:

    9d1ea41ec8be00e79a3a407df4b6de6e448a2625

The reconstruction does not constitute another physical test.
The original physical verification evidence remains authoritative.

See the [physical accelerator correctness record](../../../hardware/NUCLEO-U5A5ZJ-Q/records/2026-12-07-accelerator-check.md).

## Retained artifacts

- `reconstruct_stm32u5_history.py`: original reconstruction utility.
- `stm32u5-commit-mapping.json`: original execution mapping.

SHA-256 digests:

    d9401118813511cd0ecf10e360dcc2709fe82c1639254c819b8228bc5403670a  reconstruct_stm32u5_history.py
    032dcf7d0ab83d6444f0440d1d3a5b3cda1decb493fe00be0d78e7b1b39d0682  stm32u5-commit-mapping.json

## Historical utility limitations

The reconstruction utility is retained unchanged as engineering
evidence. It is deliberately specific to the original repository
state and is not a general-purpose history-rewriting utility.

Its guards require the pre-integration remote-tracking
references and archival tag. Those branch-state prerequisites
no longer hold following successful integration and pruning.

Executing the historical utility in the current repository is
neither necessary nor expected to succeed.

Generating new signatures would also produce different commit
identities. The retained mapping records the actual successful
reconstruction, rather than a hypothetical subsequent execution.

## Independent verification

The original and reconstructed integration trees can be
compared without modifying any repository references:

    git rev-parse 'archive/stm32u5-consolidation-verified^{tree}'

    git rev-parse '82a88c890318186deed1d88af92f99ef1c8731f4^{tree}'

    git diff --exit-code \
        archive/stm32u5-consolidation-verified \
        82a88c890318186deed1d88af92f99ef1c8731f4

Both tree identifiers must equal the common integration tree
recorded above, and the diff must be empty.
