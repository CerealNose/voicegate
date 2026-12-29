/**
 * Account type definitions
 */

/** Account plan label (kept for compatibility with the Rev.ai account shape) */
export type AccountPlan = 'free' | 'standard' | 'turbo' | 'enterprise';

/** Account information */
export interface Account {
  /** Account email */
  email: string;

  /** Remaining usage allowance in seconds */
  balanceSeconds: number;

  /** Remaining usage allowance in minutes (calculated from balanceSeconds) */
  balanceMinutes: number;

  /** Field kept for compatibility with the Rev.ai account shape */
  freeBalanceSeconds: number;

  /** Account plan */
  plan: AccountPlan;
}
