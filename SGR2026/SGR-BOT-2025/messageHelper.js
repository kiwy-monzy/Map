/* Copyright (c) Meta Platforms, Inc. and affiliates.
* All rights reserved.
*
* This source code is licensed under the license found in the
* LICENSE file in the root directory of this source tree.
*/

const sendMessage = async (phone_number_id, token, to, message) => {
  try {
    console.log('Sending message to:', to);
    console.log('Message content:', message);

    const data = {
      messaging_product: "whatsapp",
      to: to,
      recipient_type: "individual"
    };

    // If there's an interactive component, add it to the message
    if (message.interactive) {
      console.log('Sending interactive message:', message.interactive.type);
      data.type = "interactive";
      data.interactive = message.interactive;
    } else {
      console.log('Sending text message');
      data.type = "text";
      data.text = { body: message.text };
    }

    const response = await fetch(
      `https://graph.facebook.com/v12.0/${phone_number_id}/messages`,
      {
        method: "POST",
        headers: {
          "Authorization": `Bearer ${token}`,
          "Content-Type": "application/json",
        },
        body: JSON.stringify(data),
      }
    );

    const responseData = await response.json();
    console.log('WhatsApp API response:', responseData);
    return responseData;
  } catch (error) {
    console.error('Error sending message:', error);
    throw error;
  }
};

module.exports = {
  sendMessage
};
