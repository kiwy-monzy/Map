/* Copyright (c) Meta Platforms, Inc. and affiliates.
* All rights reserved.
*
* This source code is licensed under the license found in the
* LICENSE file in the root directory of this source tree.
*/

require('dotenv').config();

// Import the Express app instead of creating server
const app = require('./webHook');

// For local development
if (process.env.NODE_ENV !== 'production') {
  const port = process.env.PORT || 4500;
  app.listen(port, () => {
    console.log(`WhatsApp Webhook server listening on port ${port}`);
  });
}

// For AWS Lambda
exports.lambdaHandler = async (event, context) => {
  try {
    // Create a fake request object from the Lambda event
    const req = {
      method: event.httpMethod,
      url: event.path,
      headers: event.headers,
      body: event.body ? JSON.parse(event.body) : {}
    };

    // Create a fake response object
    const res = {
      statusCode: 200,
      headers: {},
      body: '',
      status: function(code) {
        this.statusCode = code;
        return this;
      },
      json: function(data) {
        this.body = JSON.stringify(data);
        this.headers['Content-Type'] = 'application/json';
        return this;
      },
      send: function(data) {
        this.body = data;
        return this;
      }
    };

    // Process the request through Express app
    await new Promise((resolve) => {
      app(req, res, resolve);
    });

    // Return Lambda response
    return {
      statusCode: res.statusCode,
      headers: res.headers,
      body: res.body
    };
  } catch (error) {
    console.error('Lambda handler error:', error);
    return {
      statusCode: 500,
      body: JSON.stringify({ error: 'Internal Server Error' })
    };
  }
};
