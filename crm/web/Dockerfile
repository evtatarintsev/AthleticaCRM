FROM node:24.23.0-alpine3.24 AS builder
WORKDIR /build
COPY package.json package-lock.json ./
COPY scripts/patch-xyflow-types.js ./scripts/
RUN --mount=type=cache,target=/root/.npm npm ci
COPY . .
RUN npm run check && npm run build && npm run build:admin

FROM nginx:1.30.8-alpine3.24
COPY --from=builder /build/dist/ /usr/share/nginx/html/
COPY --from=builder /build/dist-admin/ /usr/share/nginx/admin/
COPY landing/ /usr/share/nginx/landing/
COPY nginx.conf /etc/nginx/conf.d/default.conf
EXPOSE 80 8081 8082
