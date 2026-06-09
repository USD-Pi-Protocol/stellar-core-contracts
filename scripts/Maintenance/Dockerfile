FROM node:20.19.2-bookworm-slim AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY tsconfig.json ./
COPY *.ts ./
COPY container-entrypoint.sh ./
COPY src ./src
COPY tests ./tests
RUN npm run typecheck

FROM node:20.19.2-bookworm-slim
ENV NODE_ENV=production
WORKDIR /app
RUN groupadd --system maintenance && useradd --system --gid maintenance maintenance
COPY --from=build /app /app
RUN chmod 755 /app/container-entrypoint.sh
USER maintenance
ENTRYPOINT ["/app/container-entrypoint.sh"]
