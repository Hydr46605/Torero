use super::request::InteractionAction;
use super::{Client, RequestSpec};
use crate::Result;
use crate::ids::MatadorId;
use crate::interactions::{InteractionToken, Reply};

impl Client {
    /// Send a first answer once. The caller owns the deadline measured from event arrival.
    pub async fn answer_interaction(
        &self,
        interaction_id: &MatadorId,
        token: &InteractionToken,
        response: &Reply,
    ) -> Result<()> {
        response.validate()?;
        let request = RequestSpec::interaction(InteractionAction::Answer, interaction_id, token)
            .json(response)?;
        self.send(request).await?;
        Ok(())
    }

    /// Replace the whole answer. Repeat `update` if the initial answer updated a message.
    pub async fn edit_interaction_answer(
        &self,
        interaction_id: &MatadorId,
        token: &InteractionToken,
        response: &Reply,
    ) -> Result<()> {
        response.validate()?;
        let request = RequestSpec::interaction(InteractionAction::Edit, interaction_id, token)
            .json(response)?;
        self.send(request).await?;
        Ok(())
    }

    pub async fn withdraw_interaction_answer(
        &self,
        interaction_id: &MatadorId,
        token: &InteractionToken,
    ) -> Result<()> {
        let request = RequestSpec::interaction(InteractionAction::Withdraw, interaction_id, token);
        self.send(request).await?;
        Ok(())
    }
}
