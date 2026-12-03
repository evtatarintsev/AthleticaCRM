"""Аутентификация фаззера e2e (e2e/fuzz/schemathesis.toml): токен сотрудника для CRM и токен кабинета клиента.

Учётные данные — переменные FUZZ_* из e2e/fuzz/.run/fuzz.env (пишет e2e/fuzz/prepare.spec.ts). Access-токены
живут 15 минут, поэтому провайдеры обновляют их каждые 5 минут. Секцию [auth] в конфиге использовать нельзя:
с ней Schemathesis не применяет провайдеры из хуков, а кабинету провайдер-хук нужен.
"""

import os
import threading

import requests
import schemathesis

REFRESH_SECONDS = 300
CABINET_PATHS = "^/api/client-app/"


def bearer(case, token):
    """Подставляет Bearer-токен [token] в заголовки запроса [case]."""
    case.headers = case.headers or {}
    case.headers["Authorization"] = f"Bearer {token}"


@schemathesis.auth(refresh_interval=REFRESH_SECONDS).apply_to(path_regex="^/api/").skip_for(
    path_regex=CABINET_PATHS
)
class EmployeeAuth:
    """Токен владельца организации прогона: вход POST /api/auth/login по логину, паролю и филиалу."""

    def get(self, case, ctx):
        response = requests.post(
            f"{ctx.operation.base_url}/api/auth/login",
            json={
                "username": os.environ["FUZZ_EMPLOYEE_USERNAME"],
                "password": os.environ["FUZZ_EMPLOYEE_PASSWORD"],
                "branchId": os.environ["FUZZ_EMPLOYEE_BRANCH_ID"],
            },
            verify=False,
            timeout=30,
        )
        response.raise_for_status()
        return response.json()["accessToken"]

    def set(self, case, data, ctx):
        bearer(case, data)


@schemathesis.auth(refresh_interval=REFRESH_SECONDS).apply_to(path_regex=CABINET_PATHS)
class ClientAppAuth:
    """Токен аккаунта кабинета. Вход звонком одноразовый, а refresh-токен меняется при каждом
    обновлении (POST /api/client-app/auth/mobile/refresh), поэтому текущий refresh-токен хранится в памяти."""

    def __init__(self):
        self.refresh_token = os.environ["FUZZ_CLIENT_REFRESH_TOKEN"]
        self.lock = threading.Lock()

    def get(self, case, ctx):
        with self.lock:
            response = requests.post(
                f"{ctx.operation.base_url}/api/client-app/auth/mobile/refresh",
                json={"refreshToken": self.refresh_token},
                verify=False,
                timeout=30,
            )
            response.raise_for_status()
            tokens = response.json()
            self.refresh_token = tokens["refreshToken"]
            return tokens["accessToken"]

    def set(self, case, data, ctx):
        bearer(case, data)
