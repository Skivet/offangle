# The dedicated server. Build from the root of the repository:
#   docker build -f deploy/Dockerfile -t offangle-server .
FROM rust:1-slim AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p server

FROM debian:stable-slim
COPY --from=build /src/target/release/server /usr/local/bin/offangle-server
USER nobody
EXPOSE 27128/udp
ENTRYPOINT ["offangle-server"]
