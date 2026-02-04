FROM node:20-alpine

WORKDIR /app

COPY package.json ./
RUN npm install --production

COPY index.js ./

ENV WS_PORT=8080
ENV TARGET_NODE=http://slim-node-1:8545
ENV POLL_INTERVAL=2000

EXPOSE 8080

CMD ["node", "index.js"]
