<h1 align="center">Drift Metric Conformance Suite</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache--2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Publishes fixed test inputs with exact expected values for drift metrics, and checks the numbers any other tool produced against them.</strong></p>

---

## The problem

The same metric name can mean different calculations. For reference counts 50, 50, 0 and current counts 40, 40, 20, the population stability index is about 0.775 when 0.5 is added to every count and about 3.407 when 0.000001 is added.

## Build and use

```
cargo build --release
cargo test

target/release/drift_metric_conformance_suite list_vectors --vectors conformance/vectors.json
target/release/drift_metric_conformance_suite emit_inputs --vectors conformance/vectors.json --directory inputs
target/release/drift_metric_conformance_suite check --vectors conformance/vectors.json --output comparison/scipy_1_18_1.csv
```

`check` takes `--tolerance NUMBER` and `--format text|json`.

A results file is CSV with the columns `vector_name` and `value` (and optionally the convention fields), or JSON as described by `schemas/output_file.schema.json`.

Each vector is reported as `pass`, `differs`, `differs_by_convention`, or `not_covered`.

Exit codes: 0 success, 1 finding, 2 configuration or schema error, 3 unreadable input, 4 internal error.

The five metrics: Jensen-Shannon divergence, Jensen-Shannon distance, Kullback-Leibler divergence, population stability index, and L-infinity distance. There are 22 starter vectors in `conformance/vectors.json`.

## Status

Version 0.1.0. Tested on one Linux machine: 36 tests with default features, 42 with all features and local emulators. No release is tagged.

## Cloud storage (optional, never tested against a real cloud)

The default build is local only and makes no network call.

| Feature | Address | Tested against |
|---|---|---|
| `amazon_web_services` | `s3://bucket/path` | moto emulator, reading and writing |
| `microsoft_azure` | `abfss://container@account.dfs.core.windows.net/path` or `abfss://container/path` | Azurite emulator (blob endpoint only), reading and writing |
| `google_cloud` | `gs://bucket/path` | fake-gcs-server, reading only. Writing has not succeeded end to end on any emulator |

All three share the base feature `cloud_storage`. Credentials come from each platform's usual environment settings.

The emulator tests run only with `EMULATOR_TESTS=1`, and expect moto on 127.0.0.1:5001, fake-gcs-server on 4443, Azurite on 10000, and storage-testbench on 9000:

```
EMULATOR_TESTS=1 cargo test --all-features
```

`STORAGE_EMULATOR_HOST` is for local test emulators only: when set, the Google adapter sends an empty token over plain http to the host it names.

## Other libraries on the vectors

`comparison/` holds a script that runs SciPy and Evidently on the histogram vectors, with their recorded scores and reports. SciPy 1.18.1 with defaults: 10 pass, 6 named conventions, 4 infinite (no smoothing). Evidently 0.7.23: 6 named conventions, 4 mismatches the tool does not name. These describe conventions and do not say a library is wrong.

```
python comparison/compare_libraries.py conformance/vectors.json comparison
```

## The documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v2.txt) | what the tool is and why it exists |
| [Specification](docs/2_Specification_v2.txt) | requirements and rules |
| [Pseudocode](docs/3_Pseudocode_v2.txt) | the algorithms in English Readable Code |
| [Architecture](docs/4_Architecture_v2.txt) | the Rust design |
| [Refinement](docs/5_Refinement_v2.txt) | tests and findings |
| [Completion](docs/6_Completion_v2.txt) | honest status |
| [Demonstration](docs/7_Demonstration_v2.txt) | how to show it |
| [Paper](paper/drift_metric_conformance_suite_paper_v1.txt) | the announcing paper |

## The rules this repository follows

Read [CONSTITUTION.md](CONSTITUTION.md).

## License

Apache-2.0. See [LICENSE](LICENSE).
