class Utilities {
    static buildMenu({ body, button, title, rows }) {
        return {
            body,
            button,
            title,
            rows: rows.map(row => ({
                id: row.id,
                title: row.title,
                description: row.description
            }))
        };
    }

    static async dateToIso(dateStr) {
        // Convert various date formats to ISO format
        try {
            const date = new Date(dateStr);
            return date.toISOString().split('T')[0];
        } catch (error) {
            return null;
        }
    }

    static async getMnoProvider(phoneNumber) {
        // Map phone number prefixes to providers
        const prefixes = {
            '255713': 'TIGO',
            '255743': 'TIGO',
            '255763': 'TIGO',
            '255755': 'VODACOM',
            '255765': 'VODACOM',
            '255754': 'VODACOM',
            '255786': 'VODACOM',
            '255785': 'VODACOM',
            '255784': 'VODACOM',
            '255782': 'VODACOM',
            '255776': 'AIRTEL',
            '255778': 'AIRTEL',
            '255779': 'AIRTEL',
            '255744': 'HALOTEL',
            '255742': 'HALOTEL',
            '255743': 'HALOTEL',
            '255741': 'HALOTEL',
            '255748': 'HALOTEL',
            '255746': 'HALOTEL',
            '255747': 'HALOTEL',
            '255745': 'HALOTEL',
            '255628': 'TTCL',
            '255626': 'TTCL',
            '255622': 'TTCL',
            '255624': 'TTCL',
        };

        // Clean phone number and check prefixes
        const cleanNumber = phoneNumber.replace(/\D/g, '');
        for (const [prefix, provider] of Object.entries(prefixes)) {
            if (cleanNumber.startsWith(prefix)) {
                return provider;
            }
        }
        return null;
    }
}

module.exports = { Utilities }; 