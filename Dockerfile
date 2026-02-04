# SLIM-CHAIN Node Dockerfile
# Multi-stage build for optimized image size

# Stage 1: Build
FROM rust:1.83-bookworm AS builder

WORKDIR /app

# Install build dependencies
RUN apt-get update && apt-get install -y \
    clang \
    libclang-dev \
    cmake \
    && rm -rf /var/lib/apt/lists/*

# Copy Cargo files first for dependency caching
COPY Cargo.toml Cargo.lock* ./

# Create dummy src to build dependencies
RUN mkdir src && \
    echo "fn main() {}" > src/main.rs && \
    cargo build --release && \
    rm -rf src

# Copy actual source code
COPY src ./src

# Build the actual binary
RUN touch src/main.rs && cargo build --release

# Stage 2: Runtime
FROM debian:bookworm-slim

WORKDIR /app

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Copy the binary from builder
COPY --from=builder /app/target/release/slim-chain-node /app/slim-chain

# Copy configuration files if any
COPY docs ./docs

# Create data directory
RUN mkdir -p /data

# Environment variables
ENV RUST_LOG=info
ENV DATA_DIR=/data
ENV RPC_PORT=8545
ENV P2P_PORT=30303

# Expose ports
EXPOSE 8545 30303

# Health check
HEALTHCHECK --interval=30s --timeout=10s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8545/health || exit 1

# Run the node
ENTRYPOINT ["/app/slim-chain"]
