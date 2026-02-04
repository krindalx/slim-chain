FROM node:20-alpine

# Install build dependencies for better-sqlite3
RUN apk add --no-cache python3 make g++

WORKDIR /app

COPY package.json ./
RUN npm install --production

COPY index.js ./

# Create data directory
RUN mkdir -p /data

ENV BRIDGE_URL=wss://slimp2p.frux.pro/p2p
ENV RPC_PORT=8545
ENV DATA_DIR=/data
ENV RECONNECT_DELAY=5000

VOLUME /data

EXPOSE 8545

CMD ["node", "index.js"]
