FROM rust:1.95-slim-bookworm AS builder

WORKDIR /app

RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock* ./

# Arquivos dummy para cachear as dependências antes de copiar o código real.
# Precisamos de todos os entry-points declarados no Cargo.toml.
RUN mkdir -p src/bin && \
    echo "fn main() {}" > src/main.rs && \
    echo "fn main() {}" > src/bin/simulador.rs && \
    touch src/lib.rs && \
    cargo build --release --bin agendabot && \
    rm -rf src

COPY src ./src
RUN touch src/main.rs src/lib.rs && cargo build --release --bin agendabot

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/target/release/agendabot .

EXPOSE 3000

CMD ["./agendabot"]
