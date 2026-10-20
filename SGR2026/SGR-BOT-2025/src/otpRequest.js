const axios = require("axios");
const https = require("https");

class OTPRequest {
    constructor() {
        this.BASE_URL = "https://sgrticket-api.trc.co.tz/TICIDIS/api/v1";
        this.OTP_ENDPOINT = "/User/PublicPhoneLoginSendSms";
        this.VERIFY_ENDPOINT = "/User/PublicPhoneLogin";
        this.USER_DETAILS_ENDPOINT = "/User/GetPublicDetailByUserName";
        this.httpsAgent = new https.Agent({
            rejectUnauthorized: false
        });
    }

    headers(token = null) {
        const headers = {
            "accept": "application/json, text/plain, */*",
            "accept-language": "en-US",
            "access-control-allow-origin": "*",
            "content-md5": "dbb88d37fd3db261288a96d29429537e",
            "content-type": "application/json",
            "customheaderparam": "102.64.68.206",
            "origin": "https://sgrticket.trc.co.tz",
            "referer": "https://sgrticket.trc.co.tz/",
            "user-agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/132.0.0.0 Safari/537.36"
        };

        if (token) {
            headers["authorization"] = `Bearer ${token}`;
        }

        return headers;
    }

    async getUserDetails(email, token) {
        try {
            const url = `${this.BASE_URL}${this.USER_DETAILS_ENDPOINT}/${encodeURIComponent(email)}`;
            console.log("Getting user details from:", url);

            const response = await axios({
                method: 'get',
                url: url,
                headers: this.headers(token),
                httpsAgent: this.httpsAgent,
                timeout: 60000
            });

            console.log("User Details Response:", response.data);

            if (response.data && response.data.code === 200) {
                return {
                    success: true,
                    data: response.data.data
                };
            } else {
                return {
                    success: false,
                    message: response.data?.message || 'Failed to get user details'
                };
            }
        } catch (error) {
            console.error('Error getting user details:', error);
            return {
                success: false,
                message: error.response?.data?.message || 'Failed to get user details',
                error: error
            };
        }
    }

    validateRequestData(data) {
        if (!data.phone) {
            throw new Error('Phone number is required');
        }
        
        // Clean phone number to only have digits
        let phone = data.phone.toString().replace(/[^0-9]/g, '');
        
        // Remove any leading zeros
        while (phone.startsWith('0')) {
            phone = phone.substring(1);
        }
        
        // Remove 255 prefix if present
        if (phone.startsWith('255')) {
            phone = phone.substring(3);
        }
        
        return {
            phone: phone,
            isGuestUser: true
        };
    }

    async requestOneTimePassword(data) {
        try {
            const validatedData = this.validateRequestData(data);
            console.log("OTP Request Data:", validatedData);

            const url = `${this.BASE_URL}${this.OTP_ENDPOINT}`;
            console.log("Making OTP request to:", url);

            const response = await axios({
                method: 'post',
                url: url,
                data: validatedData,
                headers: this.headers(),
                httpsAgent: this.httpsAgent,
                timeout: 60000,
                validateStatus: function (status) {
                    return status >= 200 && status < 500;
                }
            });

            console.log("OTP Response:", response.data);

            if (response.data && (response.data.code === 200 || response.data.ok === true)) {
                // Store the key for verification
                this.lastRequestKey = response.data.data?.key;
                return {
                    success: true,
                    message: 'OTP sent successfully',
                    data: response.data,
                    key: this.lastRequestKey
                };
            } else {
                return {
                    success: false,
                    message: response.data?.message || 'Failed to send OTP',
                    data: response.data
                };
            }
        } catch (error) {
            console.error('Error in OTP request:', error);
            return {
                success: false,
                message: error.response?.data?.message || 'An error occurred while sending OTP',
                error: error
            };
        }
    }

    async verifyOTP(key, validationCode) {
        try {
            const url = `${this.BASE_URL}${this.VERIFY_ENDPOINT}`;
            console.log("Verifying OTP at:", url);

            const response = await axios({
                method: 'post',
                url: url,
                data: {
                    key: key,
                    validationCode: validationCode
                },
                headers: this.headers(),
                httpsAgent: this.httpsAgent,
                timeout: 60000
            });

            console.log("Verification Response:", response.data);

            if (response.data && response.data.code === 200) {
                const token = response.data.data.token;
                const email = response.data.data.user;

                // Get additional user details
                const userDetails = await this.getUserDetails(email, token);
                
                if (userDetails.success) {
                    return {
                        success: true,
                        message: 'OTP verified successfully',
                        data: response.data.data,
                        userData: {
                            token: token,
                            user: email,
                            fullName: userDetails.data.fullName,
                            phone: userDetails.data.phone,
                            birthDate: userDetails.data.birthDate,
                            nationalityType: userDetails.data.nationalityTypeName,
                            userId: userDetails.data.userId,
                            isAuthenticated: true,
                            lastVerified: new Date().toISOString()
                        }
                    };
                } else {
                    // Still return success but with basic user data
                    return {
                        success: true,
                        message: 'OTP verified successfully but could not fetch full user details',
                        data: response.data.data,
                        userData: {
                            token: token,
                            user: email,
                            isAuthenticated: true,
                            lastVerified: new Date().toISOString()
                        }
                    };
                }
            } else {
                return {
                    success: false,
                    message: response.data?.message || 'OTP verification failed',
                    data: response.data
                };
            }
        } catch (error) {
            console.error('Error in OTP verification:', error);
            return {
                success: false,
                message: error.response?.data?.message || 'OTP verification failed',
                error: error
            };
        }
    }
}

module.exports = OTPRequest; 