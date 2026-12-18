# Мебель (furniture-bot)

Discord-бот для своего сервера. Переписан с Node.js / discord.js 10 (2016)
на Rust ([poise](https://github.com/serenity-rs/poise) + [serenity](https://github.com/serenity-rs/serenity)).

## Что умеет

| Команда | Что делает |
|---|---|
| `/команды` | список команд |
| `/топ` | самые популярные команды |
| `/аватар [пользователь]` | прямая ссылка на аватар |
| `/цитата` | случайная цитата (forismatic.com, если он не ответит — из `data/quotes.txt`) |
| `/гиф тег [сколько]` | гифки с Giphy (нужен `GIPHY_API_KEY`) |
| `/матч номер-или-ссылка` | итоги матча Dota 2 по данным OpenDota |
| `/профиль ссылка` | профиль Steam: статус, баны, последние матчи в Dota 2 (нужен `STEAM_API_KEY`) |
| `/статус текст` | сменить «Играет в …» (только владельцы) |
| `/отключись` | выключить бота (только владельцы) |

Ещё бот:

- сам разбирает ссылки на матчи `dotabuff.com`, `opendota.com`, `stratz.com` и
  на профили `steamcommunity.com`, если их кинуть в чат;
- приветствует новых участников, выдаёт им роль «Ньюфани» (настраивается) и
  пишет в личку, как устроен сервер.

## Настройка

1. В [Discord Developer Portal](https://discord.com/developers/applications)
   откройте приложение → **Bot**:
   - нажмите **Reset Token** и скопируйте токен;
   - включите **Message Content Intent** (для ссылок) и **Server Members Intent** (для приветствий).
2. Пригласите бота на сервер со scope `bot applications.commands` и правами
   Send Messages, Embed Links, Manage Roles. Роль бота должна стоять выше роли новичков.
3. Скопируйте `.env.example` в `.env` и впишите токен и, по желанию, ключи Giphy и Steam.

Все секреты читаются только из переменных окружения или `.env`; `.env` в git не попадает.

## Запуск

```sh
cargo run --release
```

или в Docker:

```sh
docker build -t furniture-bot .
docker run -d --name furniture-bot --env-file .env -v furniture-data:/data furniture-bot
```

Статистика команд хранится в SQLite (`DATABASE_PATH`, по умолчанию `furniture.db`).

Глобальные слэш-команды появляются в Discord не сразу. Для отладки задайте
`DEV_GUILD_ID`, и команды зарегистрируются только на этом сервере, мгновенно.

## Разработка

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```
