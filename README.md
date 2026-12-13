# skim

Map EVM function entrypoints to the persistent storage slots they may read or write.

## Build and try it

Cargo fetches [scent v0.4.0](https://github.com/synthlike/scent/tree/v0.4.0) from GitHub. The Counter bytecode fixture comes from the same release.

From the skim repository, run the bundled Counter example with the signatures exported by sift.

```sh
cargo build --locked
./target/debug/skim --creation tests/data/counter.bin --selectors tests/data/counter.json
```

```text
SELECTOR    SIGNATURE           ENTRY   READS  WRITES  GAPS
0x3fb5c1cb  setNumber(uint256)  0x0043  -      0x00    -
0x8381f58a  number()            0x005f  0x00   -       -
0xd09de08a  increment()         0x007d  0x00   0x00    -
```

## Usage

Install locally with `cargo install --locked --path .`. Input is hex runtime bytecode with an optional `0x` prefix. Omit the file or use `-` for stdin.

```sh
skim runtime.hex
skim --json < runtime.hex
sift --json Contract.sol > signatures.json
skim --selectors signatures.json runtime.hex
```

- `--creation` uses scent's Solidity section heuristics to skip the deployment prefix. Entry offsets are always relative to runtime code.
- `--selectors` accepts a sift JSON array of selector and signature pairs. All distinct matches are shown.
- `--json` emits an array of entries with integer byte offsets, hexadecimal slot strings, signature candidates, unresolved jump offsets and a truncation flag.

## Interpretation

Each row starts at a JUMPDEST found through a PUSH4, EQ, PUSH1–PUSH3, JUMPI sequence. The walker explores both branches and follows return addresses when the abstract stack resolves them. SLOAD contributes a read and SSTORE a write. Duplicate slots are collapsed per operation.

A dash means no observation in that column. A question mark means an access was observed but the slot was unknown. GAPS lists unresolved jumps and reports `limit` if exploration reached 8192 block states for that entrypoint. The walker retains up to 32 stack values between blocks.

Treat results as estimates. Infeasible branches can add accesses. Other dispatch patterns, state established before entry, dynamic jumps, proxy implementations and external calls can hide accesses. A computed mapping key may appear as `?`. An empty result means no recognized entrypoints.

Run `cargo test --locked` from the repository root.

## License

[MIT](LICENSE)
