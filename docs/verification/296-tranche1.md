# Advanced Testing Framework (#296) tranche 1

#296 is an umbrella, not one change. Tranche 1 (this wave) lands the
zigzag fault-injection harness, the Idris protocol/Oracle contracts
and the census update. Proposed child issues to split out, each
separately acceptable:

1. Fuzz: cargo-fuzz targets for package loader + envelope decode
   (property tests exist; no fuzz target does).
2. Mutation: cargo-mutants on idaptik-core, survivor triage policy.
3. Benchmarks: criterion benches for tick, snapshot, signal step;
   baselines recorded, regression threshold stated.
4. Coverage: coverage-collect workflow + floor, no vanity percentage.
5. Chaos widening: fault classes beyond substation (peer loss is
   covered by session gates; add clock/IO faults), aspects beyond core.
6. Compatibility matrix receipt: contract-version matrix (#271) as a
   published receipt, plus net-proto matrix.
7. Proven umbrella caller workflow (patch already prepared for the
   maintainer; needs workflow permission) + `proven / verdict`
   required check once green.
8. Accessibility/usability/privacy aspect evidence declarations.

Workflow patches prepared locally (workflow permission may refuse
connector pushes): proven caller and workflow timeouts, kept with the
wave-3 working papers and supplied to the maintainer if the push is
refused. Nothing here claims a gate that does not run.
