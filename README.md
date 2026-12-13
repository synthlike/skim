# skim

Map EVM function entrypoints to the persistent storage slots they may read or write.

Version 0.2.0 recognizes Solidity mapping roots and nested mappings. Use [`--slots`](#storage-slots) to group readers and writers by slot, or `--slots --json` to include unresolved accesses and coverage gaps in a structured report.

From the repository root, run the bundled Counter example with the signatures exported by sift.

```sh
skim --creation tests/data/counter.bin --selectors tests/data/counter.json
```

```text
SELECTOR    SIGNATURE           ENTRY   READS  WRITES  GAPS
0x3fb5c1cb  setNumber(uint256)  0x0043  -      0x00    -
0x8381f58a  number()            0x005f  0x00   -       -
0xd09de08a  increment()         0x007d  0x00   0x00    -
```

The Counter bytecode fixture comes from [scent v0.4.0](https://github.com/synthlike/scent/tree/v0.4.0).

## Install

With [Rust and Cargo](https://rustup.rs/) installed, build from the repository root. Cargo fetches scent v0.4.0 from GitHub.

```sh
git clone https://github.com/synthlike/skim.git
cd skim
cargo install --locked --path .
skim --version
```

For a local build, run `cargo build --locked` and use `./target/debug/skim` in place of `skim`.

## Usage

Input is hex runtime bytecode with an optional `0x` prefix. Omit the file or use `-` for stdin.

```sh
skim runtime.hex
skim --json < runtime.hex
sift --json Contract.sol > signatures.json
skim --selectors signatures.json runtime.hex
```

- `--creation` uses scent's Solidity section heuristics to skip the deployment prefix. Entry offsets are always relative to runtime code.
- `--selectors` accepts a sift JSON array of selector and signature pairs. All distinct matches are shown.
- `--json` emits an array of entries with integer byte offsets, hexadecimal slot strings, signature candidates, unresolved jump offsets and a truncation flag.

## Storage slots

Use `--slots` to see which functions access each slot. Try the Solidity 0.8.20 Mappings fixture from evm-patterns, bundled under [MIT](tests/data/LICENSE-mappings).

```sh
skim --creation --slots tests/data/mappings.bin --selectors tests/data/mappings.json
```

```text
SLOT          READERS                                                        WRITERS
map[0x00]     getBalance(address), balances(address)                         setBalance(address,uint256)
map[0x01]     setOwner(uint256,address), getOwner(uint256), owners(uint256)  setOwner(uint256,address)
map[0x02][*]  getAllowance(address,address), allowances(address,address)     setAllowance(address,address,uint256)
```

`map[0x01]` groups keys rooted at slot 1. Each additional `[*]` represents another mapping level. The compiler reads the old word before writing the address in `setOwner`, so that function appears in both columns.

The heuristic tracks writes to scratch memory at offsets 0 and 32 followed by a 64-byte KECCAK256 from offset 0. It follows the hash within the same basic block. Other code can use this pattern too. The result identifies a likely mapping root and nesting depth, without inferring the actual key, type or hash.

Combine `--slots --json` to get an object with three fields.

- `slots` maps each slot label to its readers and writers. Each function includes the selector, entry offset and candidate signatures.
- `unknown` lists readers and writers with unresolved keys. These accesses may refer to different slots.
- `gaps` lists functions with unresolved jumps or a traversal limit, even when no storage access was observed.

## Interpretation

Each row starts at a JUMPDEST found through a PUSH4, EQ, PUSH1–PUSH3, JUMPI sequence. The walker explores both branches and follows return addresses when the abstract stack resolves them. SLOAD contributes a read and SSTORE a write. Duplicate slots are collapsed per operation.

A dash means no observation in that column. A question mark means an access was observed but the slot was unknown. GAPS lists unresolved jumps and reports `limit` if exploration reached 8192 block states for that entrypoint. The walker retains up to 32 stack values between blocks.

Treat results as estimates. Infeasible branches can add accesses. Other dispatch patterns, state established before entry, dynamic jumps, proxy implementations and external calls can hide accesses. A computed mapping key may appear as `?`. An empty result means no recognized entrypoints.

## Related tools

- [scent](https://github.com/synthlike/scent) provides the disassembler and stack walker behind skim.
- [sift](https://github.com/synthlike/sift) generates the `--selectors` JSON.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

## License

[MIT](LICENSE)
