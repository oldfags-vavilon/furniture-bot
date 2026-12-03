//! Слэш-команды. Описания из `///` попадают в подсказки Discord.

use anyhow::Result;
use poise::CreateReply;
use poise::serenity_prelude::{self as serenity, ActivityData};

use crate::bot::{self, Context};
use crate::fun;
use crate::links;
use crate::stats;

pub fn all() -> Vec<poise::Command<bot::Data, bot::Error>> {
    vec![
        commands(),
        top(),
        avatar(),
        quote(),
        gif(),
        dota_match(),
        profile(),
        status(),
        shutdown(),
    ]
}

/// Список всех команд бота
#[poise::command(slash_command, rename = "команды")]
async fn commands(ctx: Context<'_>) -> Result<()> {
    let list = ctx
        .framework()
        .options()
        .commands
        .iter()
        .filter(|c| !c.owners_only)
        .map(|c| format!("`/{}` — {}", c.name, c.description.as_deref().unwrap_or("")))
        .collect::<Vec<_>>()
        .join("\n");
    let text = format!(
        "{list}\n\nА ещё я сам разбираю ссылки на матчи dotabuff/opendota/stratz \
         и на профили Steam, если их кинуть в чат."
    );
    ctx.send(CreateReply::default().content(text).ephemeral(true))
        .await?;
    Ok(())
}

/// Самые популярные команды
#[poise::command(slash_command, rename = "топ")]
async fn top(ctx: Context<'_>) -> Result<()> {
    let rows = ctx.data().stats.top(5)?;
    ctx.say(stats::format_top(&rows)).await?;
    Ok(())
}

/// Прямая ссылка на аватар
#[poise::command(slash_command, rename = "аватар")]
async fn avatar(
    ctx: Context<'_>,
    #[rename = "пользователь"]
    #[description = "Чей аватар показать (по умолчанию ваш)"]
    user: Option<serenity::User>,
) -> Result<()> {
    let user = user.as_ref().unwrap_or_else(|| ctx.author());
    ctx.say(format!("Аватар {}: {}", user.name, user.face()))
        .await?;
    Ok(())
}

/// Случайная мысль, цитата или афоризм
#[poise::command(slash_command, rename = "цитата")]
async fn quote(ctx: Context<'_>) -> Result<()> {
    ctx.defer().await?;
    let q = fun::random_quote(&ctx.data().http).await;
    ctx.say(q).await?;
    Ok(())
}

/// Гифки по тегу с Giphy
#[poise::command(slash_command, rename = "гиф")]
async fn gif(
    ctx: Context<'_>,
    #[rename = "тег"]
    #[description = "Что искать"]
    tag: String,
    #[rename = "сколько"]
    #[description = "Сколько гифок прислать (1–5)"]
    #[min = 1]
    #[max = 5]
    count: Option<u8>,
) -> Result<()> {
    let Some(key) = ctx.data().config.giphy_api_key.as_deref() else {
        ctx.send(
            CreateReply::default()
                .content("Гифки выключены: владелец бота не задал GIPHY_API_KEY.")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    ctx.defer().await?;
    let urls = fun::giphy(
        &ctx.data().http,
        key,
        &tag,
        count.unwrap_or(1).clamp(1, 5).into(),
    )
    .await?;
    if urls.is_empty() {
        ctx.say(format!("По тегу «{tag}» ничего не нашлось."))
            .await?;
    } else {
        ctx.say(urls.join("\n")).await?;
    }
    Ok(())
}

/// Итоги матча Dota 2
#[poise::command(slash_command, rename = "матч")]
async fn dota_match(
    ctx: Context<'_>,
    #[rename = "матч"]
    #[description = "Номер матча или ссылка на dotabuff/opendota/stratz"]
    input: String,
) -> Result<()> {
    let Some(id) = links::match_id_from_input(&input) else {
        ctx.send(
            CreateReply::default()
                .content("Не вижу номера матча.")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    ctx.defer().await?;
    let embed = bot::match_embed(ctx.data(), id).await?;
    ctx.send(CreateReply::default().embed(embed)).await?;
    Ok(())
}

/// Профиль Steam: баны и последние матчи в Dota 2
#[poise::command(slash_command, rename = "профиль")]
async fn profile(
    ctx: Context<'_>,
    #[rename = "ссылка"]
    #[description = "Ссылка на профиль steamcommunity.com"]
    url: String,
) -> Result<()> {
    let Some(r) = links::steam_refs(&url).into_iter().next() else {
        ctx.send(
            CreateReply::default()
                .content("Нужна ссылка вида steamcommunity.com/id/… или /profiles/…")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    ctx.defer().await?;
    let embed = bot::profile_embed(ctx.data(), &r).await?;
    ctx.send(CreateReply::default().embed(embed)).await?;
    Ok(())
}

/// Сменить статус «Играет в …» (только для владельцев)
#[poise::command(slash_command, owners_only, rename = "статус")]
async fn status(
    ctx: Context<'_>,
    #[rename = "текст"]
    #[description = "Во что «играет» бот"]
    #[max_length = 100]
    text: String,
) -> Result<()> {
    ctx.serenity_context()
        .set_activity(Some(ActivityData::playing(text.clone())));
    ctx.say(format!("Статус «{text}» установлен")).await?;
    Ok(())
}

/// Выключить бота (только для владельцев)
#[poise::command(slash_command, owners_only, rename = "отключись")]
async fn shutdown(ctx: Context<'_>) -> Result<()> {
    ctx.say("Я повинуюсь.").await?;
    tracing::info!("выключение по команде {}", ctx.author().name);
    ctx.framework().shard_manager().shutdown_all().await;
    Ok(())
}
