FROM eclipse-temurin:25.0.5.1_2-jdk-alpine-3.24 AS builder
WORKDIR /build
COPY . .
RUN chmod +x gradlew && ./gradlew shadowJar --no-daemon

FROM eclipse-temurin:25.0.5.1_2-jre-alpine-3.24
RUN addgroup -S app && adduser -S app -G app
WORKDIR /app
COPY --from=builder /build/build/libs/athletica.jar athletica.jar
USER app
EXPOSE 8080
ENTRYPOINT ["java", "-jar", "athletica.jar"]
CMD ["serve"]
