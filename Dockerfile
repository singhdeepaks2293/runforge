# RunForge v0.1 — multi-stage build.
#   docker build -t runforge .
#   docker build --build-arg INSTALL_TERRAFORM=1 -t runforge .   # + terraform CLI
# Runtime includes ansible + python3 + openssh-client + curl.
# git is intentionally NOT installed: no Git integration in v0.1.

FROM rust:1-bookworm AS build
WORKDIR /src
# Cache dependencies first (best-effort: manifests, then sources).
COPY Cargo.* ./
COPY src ./src
# Embedded UI / migrations / assets, if present in the tree, ride along via src
# include_str!/include_bytes! — they must be inside the COPY set above.
RUN cargo build --release \
 && strip target/release/runforge \
 && cp target/release/runforge /runforge

FROM debian:bookworm-slim AS runtime
ARG INSTALL_TERRAFORM=0
ARG TERRAFORM_VERSION=1.9.8
ENV DEBIAN_FRONTEND=noninteractive \
    RUNFORGE_DATA_DIR=/data \
    HOME=/home/runforge
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      ansible python3 python3-pip openssh-client curl ca-certificates \
      tini procps \
 && if [ "$INSTALL_TERRAFORM" = "1" ]; then \
      arch="$(dpkg --print-architecture)"; \
      curl -fsSL "https://releases.hashicorp.com/terraform/${TERRAFORM_VERSION}/terraform_${TERRAFORM_VERSION}_linux_${arch}.zip" -o /tmp/tf.zip \
      && apt-get install -y --no-install-recommends unzip \
      && unzip -o /tmp/tf.zip -d /usr/local/bin terraform \
      && rm -f /tmp/tf.zip \
      && terraform version; \
    fi \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd --system --gid 10001 runforge \
 && useradd --system --uid 10001 --gid runforge --home-dir /home/runforge --create-home runforge \
 && mkdir -p /data \
 && chown -R runforge:runforge /data /home/runforge

COPY --from=build /runforge /usr/local/bin/runforge

USER runforge
WORKDIR /home/runforge
VOLUME ["/data"]
EXPOSE 8080
HEALTHCHECK --interval=15s --timeout=5s --start-period=20s --retries=3 \
  CMD curl -fsS http://127.0.0.1:8080/healthz || exit 1
ENTRYPOINT ["/usr/bin/tini", "--", "/usr/local/bin/runforge"]
CMD ["serve", "--bind", "0.0.0.0", "--port", "8080", "--data-dir", "/data"]
