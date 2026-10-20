const { Sequelize, Model, DataTypes } = require('sequelize');
const logger = require('./logger');

// Initialize SQLite database
const sequelize = new Sequelize({
    dialect: 'sqlite',
    storage: 'session_cache.db',
    logging: false
});

class Caches extends Model {
    static async latestByChatId(chatId) {
        try {
            // Get latest active session for chat ID
            const session = await Caches.findOne({
                where: {
                    chatId,
                    createdAt: {
                        [Sequelize.Op.gte]: new Date(Date.now() - 30 * 60 * 1000) // 30 minutes
                    }
                },
                order: [['createdAt', 'DESC']]
            });
            return session;
        } catch (error) {
            logger.error(`Error getting session for chat ${chatId}: ${error.message}`);
            return null;
        }
    }

    async update(data) {
        try {
            Object.assign(this, data);
            this.lastUpdated = new Date();
            await this.save();
            return this;
        } catch (error) {
            logger.error(`Error updating session: ${error.message}`);
            return null;
        }
    }
}

// Initialize Caches model
Caches.init({
    chatId: {
        type: DataTypes.STRING,
        allowNull: false
    },
    lang: DataTypes.STRING,
    boardingStationId: DataTypes.INTEGER,
    boardingStationName: DataTypes.STRING,
    landingStationId: DataTypes.INTEGER,
    landingStationName: DataTypes.STRING,
    travelDate: DataTypes.DATE,
    tripTimeTableTrainSetId: DataTypes.INTEGER,
    railwayId: DataTypes.INTEGER,
    accessToken: DataTypes.STRING,
    otpKey: DataTypes.STRING,
    seatId: DataTypes.INTEGER,
    ticketNo: DataTypes.STRING,
    price: DataTypes.FLOAT,
    passengerName: DataTypes.STRING,
    paymentPhoneNumber: DataTypes.STRING,
    payerEmail: DataTypes.STRING,
    pnrCode: DataTypes.STRING,
    data: {
        type: DataTypes.TEXT,
        get() {
            const value = this.getDataValue('data');
            return value ? JSON.parse(value) : null;
        },
        set(value) {
            this.setDataValue('data', JSON.stringify(value));
        }
    },
    createdAt: {
        type: DataTypes.DATE,
        defaultValue: Sequelize.NOW
    },
    lastUpdated: {
        type: DataTypes.DATE,
        defaultValue: Sequelize.NOW
    }
}, {
    sequelize,
    modelName: 'Caches'
});

// Create tables if they don't exist
async function createDbAndTables() {
    try {
        await sequelize.sync();
        logger.info('Database tables created successfully');
    } catch (error) {
        logger.error(`Error creating database tables: ${error.message}`);
    }
}

module.exports = {
    Caches,
    createDbAndTables
}; 