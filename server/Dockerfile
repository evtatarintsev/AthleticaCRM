FROM eclipse-temurin:25-jdk-alpine AS builder
WORKDIR /build
COPY . .
RUN chmod +x gradlew && ./gradlew shadowJar --no-daemon

FROM eclipse-temurin:25-jre-alpine
WORKDIR /app
COPY --from=builder /build/build/libs/athletica.jar athletica.jar
EXPOSE 8080
ENTRYPOINT ["java", "-jar", "athletica.jar"]
CMD ["serve"]
