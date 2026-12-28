# The dedicated server. Build from the root of the repository:
#   docker build -f deploy/Dockerfile -t offangle-server .
FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY . .
# On Alpine this gives a program that needs no other files.
RUN cargo build --release --locked -p server

# Nothing but the server: no shell, no tools, no libraries.
FROM scratch
COPY --from=build /src/target/release/server /offangle-server
USER 65534:65534
EXPOSE 27128/udp
ENTRYPOINT ["/offangle-server"]
