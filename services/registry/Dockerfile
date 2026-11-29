FROM golang:1.25-alpine AS builder
WORKDIR /src
COPY go.mod ./
COPY . .
RUN CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /out/registry-server ./cmd/registry-server \
 && CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /out/ext-cli ./cmd/ext-cli

FROM alpine:3.21
RUN adduser -D -H -u 10001 strata
WORKDIR /app
COPY --from=builder /out/registry-server /usr/local/bin/registry-server
COPY --from=builder /out/ext-cli /usr/local/bin/ext-cli
COPY openapi.yaml /app/openapi.yaml
RUN mkdir -p /data && chown strata:strata /data
USER strata
EXPOSE 8080
ENV STRATA_REGISTRY_ADDR=":8080" \
    STRATA_REGISTRY_DATA_DIR="/data"
ENTRYPOINT ["/usr/local/bin/registry-server"]
