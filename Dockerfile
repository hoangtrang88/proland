FROM rust:1-bookworm AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY data/properties ./data/properties
RUN rustup component add rustfmt
RUN cargo fmt --check && cargo test --locked && cargo build --release --locked

FROM debian:bookworm-slim
WORKDIR /app

RUN useradd --system --uid 10001 appuser
COPY --from=builder /app/target/release/proland ./proland
COPY data/properties ./data/properties
COPY public ./public

ENV PORT=10000
EXPOSE 10000
USER appuser
CMD ["./proland"]
