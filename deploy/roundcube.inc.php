<?php

/* Local configuration for Roundcube Webmail */

// ----------------------------------
// SQL DATABASE
// ----------------------------------
$_rc_database_password = trim(file_get_contents('/run/keys/web'));
$config['db_dsnw'] = 'pgsql://webmail:' . rawurlencode($_rc_database_password) . '@postgres:5432/mail';

// IMAP (收邮件)
// ----------------------------------
$config['imap_host'] = 'ssl://mailserver:993';

$mail_tls = ['ssl' => [
    'verify_peer' => true,
    'verify_peer_name' => true,
    'cafile' => '/var/mail-ca/cert.pem',
]];
$config['imap_conn_options'] = $mail_tls;
$config['smtp_conn_options'] = $mail_tls;

// SMTP (发邮件) - 仅通过独立内部网络
// ----------------------------------
$config['smtp_host'] = 'tls://mailserver:587';
$config['smtp_user'] = '%u';
$config['smtp_pass'] = '%p';
$config['smtp_auth_type'] = 'LOGIN';

// ----------------------------------
// SYSTEM
// ----------------------------------
$config['support_url'] = '';
$config['des_key'] = trim(file_get_contents('/run/keys/session'));
$config['plugins'] = [];
$config['smtp_debug'] = false;
$config['imap_debug'] = false;
$config['sql_debug'] = false;

// ----------------------------------
// UPLOAD SETTINGS
// ----------------------------------
// 限制单封邮件大小
$config['max_message_size'] = '48M';

// ----------------------------------
// UI SETTINGS
// ----------------------------------
$config['language'] = 'zh_CN';
$config['use_https'] = getenv('MAIL_HTTPS') === '1';
$config['skin'] = 'elastic';
$config['display_product_info'] = 1;

// ----------------------------------
// 只使用已保存的标题和图片。上传预览不改线上标志，恢复配置后自动切换。
$config['product_name'] = '企业邮件系统';
try {
    $mail_db = new PDO('pgsql:host=postgres;dbname=mail', 'webmail', $_rc_database_password);
    $brand = $mail_db->query('SELECT "Roundcube名称", "Roundcube_Logo" FROM 系统设置 WHERE id = 1')->fetch(PDO::FETCH_NUM);
    if ($brand && trim($brand[0] ?? '') !== '') {
        $config['product_name'] = $brand[0];
    }
    if ($brand && preg_match('~\A/uploads/([0-9a-f]{32}\.(?:png|jpg|gif|webp))\z~', $brand[1] ?? '', $parts)) {
        $file = 'branding/' . $parts[1];
        if (is_file('/var/www/html/public_html/' . $file)) {
            $config['skin_logo'] = ['elastic:*' => $file, '*' => $file];
        }
    }
} catch (PDOException $e) {
    // 初次启动时允许使用默认外观。
}
unset($_rc_database_password, $mail_db, $brand, $parts, $file);
