# Chaîne Game Boy / Game Boy Color : GBDK-2020 4.5.0 (lcc, SDCC).
# Base épinglée par empreinte ; archive épinglée par SHA-256, comme devkitarm.lock.
FROM docker.io/library/debian@sha256:311f7a192fd9a92b165a86b32fa3aae9005b11849bfb1db2d4fd784559ee464f

ARG GBDK_URL=https://github.com/gbdk-2020/gbdk-2020/releases/download/4.5.0/gbdk-linux64.tar.gz
ARG GBDK_SHA256=d7857a5f6d135ee4c249043ca26aad9f2ec8ab5d4106d97720d404114f42605c

RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl make \
 && rm -rf /var/lib/apt/lists/*

RUN curl -fsSL -o /tmp/gbdk.tar.gz "$GBDK_URL" \
 && echo "$GBDK_SHA256  /tmp/gbdk.tar.gz" | sha256sum -c - \
 && tar -xzf /tmp/gbdk.tar.gz -C /opt \
 && rm /tmp/gbdk.tar.gz

ENV GBDK_HOME=/opt/gbdk
ENV PATH=/opt/gbdk/bin:$PATH
WORKDIR /work
