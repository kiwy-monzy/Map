'use strict';

const app = require('../../app.js');
const chai = require('chai');
const expect = chai.expect;

describe('Tests index', function () {
    it('verifies successful response', async () => {
        const event = {
            httpMethod: 'GET',
            path: '/health',
            headers: {},
            body: null
        };
        
        const context = {};
        
        const result = await app.lambdaHandler(event, context);
        
        expect(result).to.be.an('object');
        expect(result.statusCode).to.equal(200);
        expect(JSON.parse(result.body)).to.deep.equal({ status: 'healthy' });
    });
});
