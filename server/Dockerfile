# Справка и политика кабинета лежат в server-rs/resources (build.gradle.kts, srcDir): сборка получает их
# именованным контекстом `rs-resources` (compose — additional_contexts, CI — build-contexts).
FROM eclipse-temurin:25.0.5.1_2-jdk-alpine-3.24 AS builder
WORKDIR /build/server
COPY . .
COPY --from=rs-resources . ../server-rs/resources
RUN chmod +x gradlew && ./gradlew shadowJar --no-daemon

FROM eclipse-temurin:25.0.5.1_2-jre-alpine-3.24
RUN addgroup -S app && adduser -S app -G app
WORKDIR /app
COPY --from=builder /build/server/build/libs/athletica.jar athletica.jar
USER app
EXPOSE 8080
ENTRYPOINT ["java", "-jar", "athletica.jar"]
CMD ["serve"]
