//! Обработка событий Discord: ссылки в чате и новые участники.

use std::time::Duration;

use anyhow::Result;
use poise::serenity_prelude::{
    self as serenity, ActivityData, CreateMessage, FullEvent, Mentionable,
};

use crate::bot::{self, Data, Error};
use crate::links;

pub async fn handle(
    framework: poise::FrameworkContext<'_, Data, Error>,
    event: &FullEvent,
) -> Result<()> {
    let ctx = framework.serenity_context;
    let data = framework.user_data;
    match event {
        FullEvent::Ready { data_about_bot } => {
            tracing::info!("бот {} подключён", data_about_bot.user.name);
            ctx.set_activity(Some(ActivityData::playing("with Rokkenjima victims")));
        }
        FullEvent::Message { new_message } => on_message(ctx, data, new_message).await,
        FullEvent::GuildMemberAddition { new_member } => welcome(ctx, data, new_member).await,
        _ => {}
    }
    Ok(())
}

/// Разбор ссылок на матчи и профили прямо из сообщений.
async fn on_message(ctx: &serenity::Context, data: &Data, msg: &serenity::Message) {
    if bot::is_from_bot(msg) {
        return;
    }
    for id in links::match_ids(&msg.content) {
        let reply = match bot::match_embed(data, id).await {
            Ok(embed) => CreateMessage::new().embed(embed),
            Err(e) => CreateMessage::new().content(format!(
                "Не получилось открыть матч {id}: {}",
                bot::user_error(&e)
            )),
        };
        send(ctx, msg, reply).await;
    }
    if data.steam.is_some() {
        for r in links::steam_refs(&msg.content) {
            let reply = match bot::profile_embed(data, &r).await {
                Ok(embed) => CreateMessage::new().embed(embed),
                Err(e) => CreateMessage::new().content(format!(
                    "Не получилось открыть профиль: {}",
                    bot::user_error(&e)
                )),
            };
            send(ctx, msg, reply).await;
        }
    }
}

async fn send(ctx: &serenity::Context, msg: &serenity::Message, reply: CreateMessage) {
    let reply = reply
        .reference_message(msg)
        .allowed_mentions(serenity::CreateAllowedMentions::new().replied_user(false));
    if let Err(e) = msg.channel_id.send_message(ctx, reply).await {
        tracing::warn!("не удалось ответить в канал {}: {e}", msg.channel_id);
    }
}

/// Приветствие, роль новичка и личное сообщение с правилами.
async fn welcome(ctx: &serenity::Context, data: &Data, member: &serenity::Member) {
    let guild = match member.guild_id.to_partial_guild(ctx).await {
        Ok(g) => g,
        Err(e) => {
            tracing::warn!("не удалось получить сервер {}: {e}", member.guild_id);
            return;
        }
    };
    let user = &member.user;
    let owner = guild.owner_id.mention();
    let role_name = &data.config.newbie_role;

    if let Some(channel) = data.config.welcome_channel.or(guild.system_channel_id) {
        let text = format!(
            "🔹🔷🆕🔷🔹\nПриветствуйте нового участника!\n{user}, добро пожаловать на сервер \
             **{}**\nТеперь ты {role_name}!\n🔹🔷🆕🔷🔹",
            guild.name,
            user = user.mention(),
        );
        if let Err(e) = channel.say(ctx, text).await {
            tracing::warn!("приветствие в {channel} не отправлено: {e}");
        }
    }

    match guild.roles.values().find(|r| &r.name == role_name) {
        Some(role) => {
            if let Err(e) = member.add_role(ctx, role.id).await {
                tracing::warn!("роль «{role_name}» не выдана {}: {e}", user.name);
            }
        }
        None => tracing::warn!("на сервере {} нет роли «{role_name}»", guild.name),
    }

    let dm = format!(
        "Добро пожаловать на **{}**!\n\
         Я — личный обслуживающий бот этого сервера, сейчас разъясню весь положняк.\n\
         Ваш текущий статус — {role_name}.\n\
         С организационными вопросами обращайтесь к {owner}.\n\
         Справа от чата список участников: чем выше группа, тем больше у неё прав. \
         Цветной ник и особый статус тоже выдаёт {owner}.\n\
         Слева список каналов: сверху текстовые, снизу голосовые.\n\
         С любовью ❤️\nВаша мебель.",
        guild.name
    );
    if let Err(e) = user
        .direct_message(ctx, CreateMessage::new().content(dm))
        .await
    {
        tracing::info!("личка {} закрыта: {e}", user.name);
        return;
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
    let _ = user
        .direct_message(
            ctx,
            CreateMessage::new().content(
                "Ах да, на случай если ты хикка: не стесняйся заходить в голосовые каналы \
                 и писать в текстовых. Нашёл интересный контент? Поделись с остальными 😉",
            ),
        )
        .await;
}
