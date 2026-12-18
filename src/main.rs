//! «Мебель» — Discord-бот для своего сервера.

mod bot;
mod commands;
mod config;
mod dota;
mod events;
mod fun;
mod links;
mod stats;
mod steam;

use anyhow::{Context as _, Result};
use poise::CreateReply;
use poise::serenity_prelude::{self as serenity, GatewayIntents};
use tracing_subscriber::EnvFilter;

use crate::bot::{Data, Error};
use crate::config::Config;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = Config::from_env()?;
    let http = reqwest::Client::builder()
        .user_agent(concat!("furniture-bot/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(15))
        .build()?;
    let stats = stats::Stats::open(&config.database_path)
        .with_context(|| format!("не открывается база {}", config.database_path))?;
    let steam = config
        .steam_api_key
        .clone()
        .map(|key| steam::Steam::new(http.clone(), key));
    if steam.is_none() {
        tracing::warn!("STEAM_API_KEY не задан: ссылки на профили Steam разбираться не будут");
    }
    if config.giphy_api_key.is_none() {
        tracing::warn!("GIPHY_API_KEY не задан: /гиф выключена");
    }

    let token = config.discord_token.clone();
    let owners = config.owners.clone();
    let dev_guild = config.dev_guild;
    let data = Data {
        dota: dota::OpenDota::new(http.clone()),
        config,
        http,
        steam,
        stats,
    };

    let options = poise::FrameworkOptions {
        commands: commands::all(),
        owners,
        on_error: |error| Box::pin(on_error(error)),
        post_command: |ctx| {
            Box::pin(async move {
                if let Err(e) = ctx.data().stats.record(&ctx.command().qualified_name) {
                    tracing::warn!("статистика не записана: {e:#}");
                }
            })
        },
        event_handler: |framework, event| Box::pin(events::handle(framework, event)),
        ..Default::default()
    };

    let framework = poise::Framework::builder()
        .options(options)
        .setup(move |ctx, _ready, framework| {
            Box::pin(async move {
                let commands = &framework.options().commands;
                match dev_guild {
                    Some(guild) => poise::builtins::register_in_guild(ctx, commands, guild).await?,
                    None => poise::builtins::register_globally(ctx, commands).await?,
                }
                Ok(data)
            })
        })
        .build();

    // MESSAGE_CONTENT нужен для разбора ссылок, GUILD_MEMBERS — для приветствий.
    // Оба интента надо включить в Developer Portal → Bot → Privileged Gateway Intents.
    let intents = GatewayIntents::non_privileged()
        | GatewayIntents::MESSAGE_CONTENT
        | GatewayIntents::GUILD_MEMBERS;

    let mut client = serenity::ClientBuilder::new(token, intents)
        .framework(framework)
        .await?;

    let shards = client.shard_manager.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            tracing::info!("получен сигнал остановки");
            shards.shutdown_all().await;
        }
    });

    client.start().await?;
    Ok(())
}

async fn on_error(error: poise::FrameworkError<'_, Data, Error>) {
    match error {
        poise::FrameworkError::Setup { error, .. } => {
            tracing::error!("не удалось запустить бота: {error:#}");
        }
        poise::FrameworkError::Command { error, ctx, .. } => {
            tracing::warn!("ошибка в /{}: {error:#}", ctx.command().qualified_name);
            let _ = ctx
                .send(
                    CreateReply::default()
                        .content(format!("Не получилось: {}", bot::user_error(&error)))
                        .ephemeral(true),
                )
                .await;
        }
        other => {
            if let Err(e) = poise::builtins::on_error(other).await {
                tracing::error!("ошибка при обработке ошибки: {e}");
            }
        }
    }
}
